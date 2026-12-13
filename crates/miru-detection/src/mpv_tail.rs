//! mpv can signal EOF before displaying the last frame. Wait only for a
//! reported endpoint, then confirm the same active clip and no interruptions.
//! No interpolation, artificial timestamps, transport commands or polling.
use super::{Tracker, millis, now_ms};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

const CHECKS: &[&str] = &[
    "path",
    "duration",
    "eof-reached",
    "seeking",
    "pause",
    "paused-for-cache",
    "video-format",
    "speed",
    "time-pos",
];
const CHECK_ID: u64 = 1000;

fn consistent(key: &str, value: &Value, expected: &str, tracker: &Tracker) -> bool {
    match key {
        "path" => value.as_str() == Some(expected),
        "duration" | "time-pos" => millis(value) == Some(tracker.duration),
        "eof-reached" => value == true,
        "seeking" | "pause" | "paused-for-cache" => value == false,
        "video-format" => value.as_str().is_some_and(|s| !s.is_empty()),
        "speed" => value.as_f64() == tracker.rate && tracker.rate.is_some(),
        _ => false,
    }
}

pub(super) fn terminal_readback(
    stream: &mut BufReader<UnixStream>,
    expected: &str,
    tracker: &Tracker,
) -> Option<i64> {
    let start = Instant::now();
    let readback_by = start + Duration::from_millis(200);
    let deadline = start + Duration::from_millis(500);
    let mut last = tracker.position?;
    let mut observed = (last == tracker.duration).then_some(tracker.position_at);
    let mut checking = false;
    let mut confirmed = [false; CHECKS.len()];
    while Instant::now() < deadline {
        // One snapshot only. The property notification can be coalesced by
        // mpv; in that case the readback itself must show the exact endpoint.
        if !checking && (observed.is_some() || Instant::now() >= readback_by) {
            let mut peer = stream.get_ref();
            for (index, key) in CHECKS.iter().enumerate() {
                let command =
                    json!({"command":["get_property",key],"request_id":CHECK_ID+index as u64});
                writeln!(peer, "{command}").ok()?;
            }
            checking = true;
        }
        let until = if checking { deadline } else { readback_by };
        let timeout = until.saturating_duration_since(Instant::now());
        if timeout.is_zero() {
            continue;
        }
        stream.get_ref().set_read_timeout(Some(timeout)).ok()?;
        let mut line = String::new();
        match stream.read_line(&mut line) {
            Ok(0) => return None,
            Ok(_) => (),
            Err(e)
                if !checking
                    && line.is_empty()
                    && matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue;
            }
            Err(_) => return None,
        }
        let msg = serde_json::from_str::<Value>(&line).ok()?;
        if let Some(id) = msg["request_id"]
            .as_u64()
            .and_then(|v| v.checked_sub(CHECK_ID))
        {
            let i = usize::try_from(id).ok()?;
            let key = *CHECKS.get(i)?;
            if !checking
                || confirmed[i]
                || msg["error"] != "success"
                || !consistent(key, &msg["data"], expected, tracker)
            {
                return None;
            }
            if key == "time-pos" {
                observed.get_or_insert_with(now_ms);
            }
            confirmed[i] = true;
            if confirmed.iter().all(|sent| *sent) {
                return observed;
            }
            continue;
        }
        match msg["event"].as_str() {
            Some("property-change") => match msg["name"].as_str() {
                Some("time-pos") => {
                    let position = millis(&msg["data"])?;
                    if position < last || position > tracker.duration {
                        return None;
                    }
                    if position == tracker.duration {
                        observed.get_or_insert_with(now_ms);
                    }
                    last = position;
                }
                Some(key)
                    if CHECKS.contains(&key)
                        && !consistent(key, &msg["data"], expected, tracker) =>
                {
                    return None;
                }
                _ => (),
            },
            Some(
                "start-file" | "end-file" | "seek" | "file-loaded" | "shutdown"
                | "playback-restart",
            ) => return None,
            _ => (),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Shutdown;

    const FILE: &str = "/fixture/MiruSync.fixture.S01E01.mp4";

    fn active() -> Tracker {
        let mut tracker = Tracker::default();
        for (t, event) in [
            json!({"event":"start-file"}),
            json!({"event":"property-change","name":"path","data": FILE}),
            json!({"event":"property-change","name":"video-format","data":"h264"}),
            json!({"event":"property-change","name":"duration","data":16.0}),
            json!({"event":"property-change","name":"speed","data":1.0}),
            json!({"event":"property-change","name":"container-fps","data":25.0}),
            json!({"event":"property-change","name":"time-pos","data":15.84}),
            json!({"event":"playback-restart"}),
            json!({"event":"property-change","name":"time-pos","data":15.88}),
            json!({"event":"property-change","name":"time-pos","data":15.92}),
            json!({"event":"property-change","name":"time-pos","data":15.96}),
        ]
        .iter()
        .enumerate()
        {
            tracker.event(event, FILE, "clip", 40 * t as i64, &mut |_| {});
        }
        tracker
    }

    fn replies() -> Vec<Value> {
        [
            json!(FILE), json!(16.0), json!(true), json!(false), json!(false),
            json!(false), json!("h264"), json!(1.0), json!(16.0)
        ].into_iter().enumerate().map(|(id, data)| {
            json!({"request_id": CHECK_ID + id as u64, "data": data, "error": "success"})
        }).collect()
    }

    fn answer(tracker: &Tracker, data: &[Value]) -> Option<i64> {
        let (local, mut remote) = UnixStream::pair().unwrap();
        for msg in data {
            writeln!(remote, "{msg}").unwrap();
        }
        remote.shutdown(Shutdown::Write).unwrap();
        let result = terminal_readback(&mut BufReader::new(local), FILE, tracker);
        if result.is_some() {
            let commands = BufReader::new(remote)
                .lines()
                .map(|line| {
                    serde_json::from_str::<Value>(&line.unwrap()).unwrap()["command"].clone()
                })
                .collect::<Vec<_>>();
            assert_eq!(
                commands,
                CHECKS
                    .iter()
                    .map(|key| json!(["get_property", key]))
                    .collect::<Vec<_>>()
            );
        }
        result
    }

    #[test]
    fn requires_adjacent_frames_without_player_interruptions() {
        assert!(active().qualifies());
        for event in [
            json!({"event":"seek"}),
            json!({"event":"property-change","name":"pause","data":true}),
            json!({"event":"property-change","name":"seeking","data":true}),
            json!({"event":"property-change","name":"paused-for-cache","data":true}),
            json!({"event":"property-change","name":"duration","data":null}),
            json!({"event":"property-change","name":"container-fps","data":0}),
            json!({"event":"property-change","name":"time-pos","data":12.5}),
            json!({"event":"end-file","reason":"eof"}),
        ] {
            let mut t = active();
            t.event(&event, FILE, "clip", 480, &mut |_| {});
            assert!(!t.qualifies(), "{event}");
        }
    }

    #[test]
    fn exact_readback_preserves_capture_time_and_requires_every_reply() {
        let mut t = active();
        t.event(
            &json!({"event":"property-change","name":"time-pos","data":16.0}),
            FILE,
            "clip",
            440,
            &mut |_| {},
        );
        assert!(t.qualifies());
        assert_eq!(answer(&t, &replies()), Some(440));
        for (index, wrong) in [
            json!("/different.mkv"),
            json!(15.9),
            json!(false),
            json!(true),
            json!(true),
            json!(true),
            json!(null),
            json!(1.5),
            json!(15.999),
        ]
        .into_iter()
        .enumerate()
        {
            let mut bad = replies();
            bad[index]["data"] = wrong;
            assert_eq!(answer(&t, &bad), None, "{}", CHECKS[index]);
            bad.remove(index);
            assert_eq!(answer(&t, &bad), None, "{}", CHECKS[index]);
        }
        let mut twice = replies();
        twice.insert(1, twice[0].clone());
        assert_eq!(answer(&t, &twice), None);
    }

    #[test]
    fn queued_seek_or_file_swap_invalidates_the_terminal_snapshot() {
        let t = active();
        let mut complete = replies();
        complete.insert(
            0,
            json!({"event":"property-change","name":"time-pos","data":16.0}),
        );
        assert!(answer(&t, &complete).is_some());
        for event in [
            json!({"event":"start-file"}),
            json!({"event":"playback-restart"}),
            json!({"event":"seek"}),
            json!({"event":"end-file","reason":"eof"}),
            json!({"event":"property-change","name":"time-pos","data":15.98}),
            json!({"event":"property-change","name":"path","data":"/other/video.mp4"}),
            json!({"event":"property-change","name":"pause","data":true}),
            json!({"event":"property-change","name":"paused-for-cache","data":true}),
        ] {
            let mut stale = complete.clone();
            stale.insert(4, event);
            assert_eq!(answer(&t, &stale), None);
        }
    }
}

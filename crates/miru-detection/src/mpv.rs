//! One user-selected video, one privately connected mpv child. No daemon,
//! open IPC listener, scraped status text or access to other mpv instances.
use super::Error;
use super::session::{Session, now_ms, title};
use miru_core::{Observation, Playback};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, Stdio};

/// Play and track a single local file in mpv on Unix. Blocks until the player
/// closes. Run off the UI thread. The child uses an isolated configuration;
/// changing to a different file in the window does not opt that file in.
pub fn play_mpv(path: &Path, notify: impl FnMut(Observation)) -> Result<(), Error> {
    run(path, false, notify, |_, _| {})
}

fn run(
    path: &Path,
    headless: bool,
    mut notify: impl FnMut(Observation),
    mut on_message: impl FnMut(&Value, &UnixStream),
) -> Result<(), Error> {
    let file = path.canonicalize().map_err(|_| Error::File)?;
    let expected = file
        .to_str()
        .filter(|_| file.is_file())
        .ok_or(Error::File)?;
    let name = file
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(title)
        .ok_or(Error::File)?;
    let (mut local, remote) = UnixStream::pair().map_err(|_| Error::Mpv)?;
    if headless {
        local
            .set_read_timeout(Some(std::time::Duration::from_secs(10)))
            .map_err(|_| Error::Mpv)?;
    }
    let mut command = Command::new("mpv");
    command.args([
        "--no-config",
        "--load-scripts=no",
        "--input-terminal=no",
        "--terminal=no",
        "--ytdl=no",
        "--input-ipc-client=fd://0",
        // With the default auto-close, mpv can destroy its timeline before
        // it reports the final displayed frame. Keep the private child only
        // through terminal readback. Closing its inherited descriptor exits it.
        "--keep-open=yes",
        "--keep-open-pause=no",
    ]);
    if headless {
        command.args(["--vo=null", "--ao=null"]);
    }
    let mut child = command
        .arg("--")
        .arg(&file)
        .stdin(Stdio::from(OwnedFd::from(remote)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::MpvMissing)?;
    drop(command);
    let mut tracker = Tracker::default();
    let result = (|| {
        for (i, key) in PROPERTIES.iter().enumerate() {
            let id = i + 1;
            let request = json!({"command":["observe_property",id,key],"request_id":id});
            writeln!(local, "{request}").map_err(|_| Error::Mpv)?;
        }
        let mut stream = BufReader::new(local);
        let mut message = String::new();
        loop {
            message.clear();
            match stream.read_line(&mut message) {
                Ok(0) => break,
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(_) => return Err(Error::Mpv),
            }
            let event: Value = serde_json::from_str(&message).map_err(|_| Error::Mpv)?;
            if event.get("error").is_some_and(|result| result != "success") {
                return Err(Error::Mpv);
            }
            if event["event"] == "property-change"
                && event["name"] == "eof-reached"
                && event["data"] == true
            {
                if tracker.qualifies()
                    && let Some(at) = terminal_readback(&mut stream, expected, &tracker)
                {
                    tracker.deliver(&name, at, tracker.duration, Playback::Ended, &mut notify);
                }
                break;
            }
            tracker.event(&event, expected, &name, now_ms(), &mut notify);
            on_message(&event, stream.get_ref());
        }
        Ok(())
    })();
    tracker.session.stop(now_ms(), &mut notify);
    // Closing the private IPC descriptor above asks this child to quit.
    let status = child.wait().map_err(|_| Error::Mpv)?;
    result?;
    if !status.success() {
        return Err(Error::Mpv);
    }
    if tracker.last_delivery.is_none() {
        return Err(Error::NoVideo);
    }
    Ok(())
}

const PROPERTIES: &[&str] = &[
    "path",
    "pause",
    "paused-for-cache",
    "seeking",
    "speed",
    "duration",
    "time-pos",
    "audio-pts",
    "video-format",
    "container-fps",
    "eof-reached",
];

#[path = "mpv_tail.rs"]
mod tail;
use tail::terminal_readback;

#[derive(Default)]
struct Tracker {
    session: Session,
    selected: bool,
    video: bool,
    ready: bool,
    paused: bool,
    stalled: bool,
    seeking: bool,
    rate: Option<f64>,
    duration: u64,
    position: Option<u64>,
    position_at: i64,
    audio: Option<u64>,
    last_delivery: Option<(i64, u64)>,
    wait_for_position: bool,
    frame_ms: Option<f64>,
    contiguous_frames: u32,
}

fn millis(data: &Value) -> Option<u64> {
    data.as_f64()
        .filter(|x| (0.0..i64::MAX as f64 / 1000.0).contains(x))
        .map(|x| (x * 1000.).round() as u64)
}

impl Tracker {
    fn event(
        &mut self,
        event: &Value,
        expected: &str,
        name: &str,
        at: i64,
        emit: &mut impl FnMut(Observation),
    ) {
        let mut time_only = false;
        match event["event"].as_str() {
            Some("start-file") => {
                self.session.stop(at, emit);
                self.selected = false;
                self.video = false;
                self.ready = false;
                self.position = None;
                self.contiguous_frames = 0;
                self.frame_ms = None;
                self.audio = None;
                self.wait_for_position = false;
                self.duration = 0;
                self.seeking = true;
                return;
            }
            Some("end-file") => {
                // "eof" alone can also mean truncated media. Never turn
                // the estimated duration into an observed position.
                self.session.stop(at, emit);
                self.ready = false;
                self.selected = false;
                return;
            }
            Some("seek") => {
                self.seeking = true;
                self.audio = None;
                self.wait_for_position = true;
            }
            Some("playback-restart") => {
                self.ready = true;
                self.seeking = false;
            }
            Some("property-change") => {
                let data = &event["data"];
                match event["name"].as_str() {
                    Some("path") => {
                        self.selected = data.as_str() == Some(expected);
                        if !self.selected {
                            self.session.stop(at, emit);
                        }
                    }
                    Some("pause") => self.paused = data.as_bool().unwrap_or(true),
                    Some("paused-for-cache") => self.stalled = data.as_bool().unwrap_or(false),
                    Some("seeking") => {
                        self.seeking = data.as_bool().unwrap_or(true);
                        if self.seeking && self.ready {
                            self.wait_for_position = true;
                            self.audio = None;
                        }
                    }
                    Some("speed") => self.rate = data.as_f64(),
                    Some("duration") => self.duration = millis(data).unwrap_or(0),
                    Some("container-fps") => {
                        self.frame_ms = data
                            .as_f64()
                            .filter(|fps| *fps > 0.0)
                            .map(|fps| 1000.0 / fps)
                            .filter(|ms| ms.is_finite());
                        return;
                    }
                    Some("time-pos") => {
                        let Some(position) = millis(data) else {
                            return;
                        };
                        let adjacent =
                            self.position
                                .zip(self.frame_ms)
                                .is_some_and(|(last, frame)| {
                                    position > last
                                        && ((position - last) as f64 - frame).abs() <= 2.0
                                });
                        self.contiguous_frames = if adjacent {
                            self.contiguous_frames.saturating_add(1)
                        } else {
                            0
                        };
                        self.position = Some(position);
                        self.position_at = at;
                        self.wait_for_position = false;
                        time_only = true;
                    }
                    Some("audio-pts") => {
                        self.audio = millis(data);
                        if self.audio.is_none() {
                            return;
                        }
                        time_only = true;
                    }
                    Some("video-format") => {
                        if data.is_null() {
                            return;
                        }
                        self.video = data.as_str().is_some_and(|v| !v.is_empty());
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        if self.seeking || self.paused || self.stalled || self.wait_for_position || !self.selected {
            self.contiguous_frames = 0;
        }
        if !self.selected || !self.ready || !self.video {
            return;
        }
        let Some(position) = self.position else {
            return;
        };
        // The presentation clock can trail decoded video by several frames.
        // Use an audio output timestamp only when it agrees with the video;
        // a later video event is not a fresh sample of an older audio timestamp.
        let synchronized = self.audio.filter(|audio| audio.abs_diff(position) <= 250);
        if time_only && synchronized.is_some() && event["name"] == "time-pos" {
            return;
        }
        let position = synchronized.unwrap_or(position);
        let state = if self.seeking || self.wait_for_position {
            Playback::Seeking
        } else if self.stalled {
            Playback::Buffering
        } else if self.paused {
            Playback::Paused
        } else {
            Playback::Playing
        };
        // mpv can report every decoded frame. Coalesce position-only changes
        // into a measured sample without delaying pause/seek/speed boundaries.
        if time_only && self.session.playing() && self.coalesce(at, position) {
            return;
        }
        self.deliver(name, at, position, state, emit);
    }

    fn qualifies(&self) -> bool {
        self.selected
            && self.ready
            && self.video
            && self.session.playing()
            && !self.seeking
            && !self.paused
            && !self.stalled
            && !self.wait_for_position
            && self.contiguous_frames >= 3
            && self.duration > 0
            && self
                .position
                .zip(self.frame_ms)
                .is_some_and(|(position, frame)| {
                    position <= self.duration
                        && (self.duration - position) as f64 <= (2.0 * frame + 2.0).min(250.0)
                })
    }

    fn coalesce(&self, at: i64, position: u64) -> bool {
        let Some((prev_at, prev_pos)) = self.last_delivery else {
            return false;
        };
        let elapsed = at.saturating_sub(prev_at);
        if elapsed >= 5_000 || position < prev_pos {
            return false;
        }
        let expected = elapsed.max(0) as f64 * self.rate.unwrap_or(1.0);
        let advance = (position - prev_pos) as f64;
        // A discontinuity must reach core immediately, not become plausible
        // later as a result of waiting. mpv also emits explicit seek events.
        if advance > expected + 250.0 {
            return false;
        }
        // Video timestamps lead the presentation clock by a frame at startup
        // and can arrive in batches. Wait for corroborating *new* frames
        // rather than adjusting timestamps or inventing intermediate samples.
        if advance > expected + (expected * 0.015).min(75.) {
            return true;
        }
        let percent = |ms: u64| u128::from(ms) * 100 / u128::from(self.duration.max(1));
        let boundary = self.duration > 0 && percent(position) > percent(prev_pos);
        elapsed < 1000 && !boundary
    }

    fn deliver(
        &mut self,
        name: &str,
        at: i64,
        position: u64,
        state: Playback,
        emit: &mut impl FnMut(Observation),
    ) {
        self.session.push(
            Observation {
                title: name.into(),
                source: "mpv:local".into(),
                state,
                at_ms: at,
                position_ms: position,
                duration_ms: self.duration,
                rate: self.rate.unwrap_or(1.0),
                ..Observation::default()
            },
            &mut |o| {
                self.last_delivery = Some((at, position));
                emit(o);
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::{Action, Library};

    #[test]
    #[ignore = "requires mpv and MIRU_MPV_FIXTURE pointing to the synthetic 16-second clip"]
    fn real_mpv_to_sqlite() {
        let fixture = std::env::var_os("MIRU_MPV_FIXTURE").expect("MIRU_MPV_FIXTURE");
        let library = Library::memory().unwrap();
        let mut count = 0;
        run(
            Path::new(&fixture),
            true,
            |o| {
                let row = library.observe(&o).unwrap().unwrap();
                eprintln!(
                    "{:?} pos={}ms viewed={}ms watched={}",
                    o.state, o.position_ms, row.viewed_ms, row.watched
                );
                count += 1;
            },
            |_, _| {},
        )
        .unwrap();
        let rows = library.list().unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!((row.season, row.episode), (Some(1), Some(1)));
        assert_eq!(row.duration_ms, 16_000);
        assert!(row.watched && !row.playing);
        assert!(count > 2);
        assert_eq!(
            library
                .events(0)
                .unwrap()
                .iter()
                .map(|e| e.action)
                .collect::<Vec<_>>(),
            vec![Action::Watching, Action::Watched]
        );
    }

    #[test]
    #[ignore = "requires mpv and MIRU_MPV_FIXTURE pointing to the synthetic 16-second clip"]
    fn real_mpv_threshold_matrix() {
        const DURATION: u64 = 16_000;
        let fixture = std::env::var_os("MIRU_MPV_FIXTURE").expect("MIRU_MPV_FIXTURE");
        let mut capture = Vec::new();
        // Keep SQLite work out of the IPC capture loop so each threshold sees
        // the same real timeline without the test delaying frame delivery.
        run(Path::new(&fixture), true, |o| capture.push(o), |_, _| {}).unwrap();
        assert_eq!(capture.first().unwrap().state, Playback::Playing);
        assert!(matches!(
            capture.last().unwrap().state,
            Playback::Ended | Playback::Stopped
        ));
        let strict = std::env::var_os("MIRU_MPV_REQUIRE_100").is_some_and(|v| v == "1");
        let mut previous_crossing = None;
        for threshold in [1, 25, 50, 75, 90, 100] {
            let db = Library::memory().unwrap();
            db.set_threshold(threshold).unwrap();
            let required = DURATION * u64::from(threshold) / 100;
            let mut first = None;
            for (index, observation) in capture.iter().enumerate() {
                let row = db.observe(observation).unwrap().unwrap();
                assert_eq!(row.duration_ms, DURATION);
                if index == 0 {
                    assert_eq!(row.viewed_ms, 0);
                    assert!(row.playing && row.watching && !row.watched);
                }
                assert_eq!(
                    row.watched,
                    row.viewed_ms >= required,
                    "{threshold}% at observation {index}"
                );
                if row.watched && first.is_none() {
                    first = Some((index, row.viewed_ms, observation.at_ms));
                }
            }
            let rows = db.list().unwrap();
            assert_eq!(rows.len(), 1);
            let row = &rows[0];
            assert_eq!((row.season, row.episode), (Some(1), Some(1)));
            assert!(!row.playing);
            assert!(row.viewed_ms <= DURATION);
            let journal = db.events(0).unwrap();
            assert_eq!(journal[0].action, Action::Watching);
            assert_eq!(journal[0].viewed_ms, 0);
            assert_eq!(journal[0].at_ms, capture[0].at_ms);
            eprintln!(
                "threshold={threshold}% required_ms={required} first_ms={:?} final_ms={} events={}",
                first.map(|(_, ms, _)| ms),
                row.viewed_ms,
                journal.len()
            );
            if let Some((index, viewed, at)) = first {
                assert!(previous_crossing.is_none_or(|last| index >= last));
                previous_crossing = Some(index);
                assert_eq!(journal.len(), 2);
                let watched = &journal[1];
                assert_eq!(watched.action, Action::Watched);
                assert_eq!((watched.viewed_ms, watched.at_ms), (viewed, at));
                assert_eq!((watched.media_id, watched.duration_ms), (row.id, DURATION));
            } else {
                assert_eq!(journal.len(), 1);
                assert_eq!(
                    threshold, 100,
                    "the uninterrupted fixture must reach every threshold below 100%"
                );
                assert!(
                    !strict,
                    "strict EOF trial undercounted: {} of {DURATION} ms verified",
                    row.viewed_ms
                );
            }
            for observation in &capture {
                assert!(db.observe(observation).unwrap().is_none());
            }
            assert_eq!(db.events(0).unwrap(), journal);
            assert_eq!(db.list().unwrap(), rows);
        }
    }

    #[test]
    #[ignore = "requires mpv and MIRU_MPV_FIXTURE pointing to the synthetic 16-second clip"]
    fn real_mpv_pause_and_seek_do_not_complete() {
        let fixture = std::env::var_os("MIRU_MPV_FIXTURE").expect("MIRU_MPV_FIXTURE");
        let library = Library::memory().unwrap();
        let mut commands = 0;
        let mut states = vec![];
        run(
            Path::new(&fixture),
            true,
            |o| {
                library.observe(&o).unwrap();
                states.push(o.state);
            },
            |event, mut peer| {
                // Only the isolated synthetic video child is ever controlled.
                let property = event["name"].as_str();
                let data = &event["data"];
                let command = match (commands, property) {
                    (0, Some("time-pos")) if millis(data).is_some_and(|t| t >= 1000) => {
                        json!(["set_property", "pause", true])
                    }
                    (1, Some("pause")) if data == true => json!(["seek", 14, "absolute+exact"]),
                    (2, Some("time-pos")) if millis(data).is_some_and(|t| t >= 13_500) => {
                        json!(["set_property", "pause", false])
                    }
                    _ => return,
                };
                commands += 1;
                writeln!(
                    peer,
                    "{}",
                    json!({"command":command,"request_id":100+commands})
                )
                .unwrap();
            },
        )
        .unwrap();
        assert_eq!(commands, 3);
        assert!(states.contains(&Playback::Paused));
        assert!(states.contains(&Playback::Seeking));
        let row = &library.list().unwrap()[0];
        eprintln!(
            "pause+seek: viewed={}ms watched={} playing={}",
            row.viewed_ms, row.watched, row.playing
        );
        assert!(row.viewed_ms < 5_000);
        assert!(!row.watched && !row.playing);
        assert_eq!(library.events(0).unwrap().len(), 1);
    }

    #[test]
    fn another_file_cannot_inherit_consent_or_report_activity() {
        let mut tracker = Tracker::default();
        let mut events = vec![];
        let expected = "/private/Chosen.mkv";
        for (i, event) in [
            json!({"event":"start-file"}),
            json!({"event":"property-change","name":"path","data":expected}),
            json!({"event":"property-change","name":"video-format","data":"h264"}),
            json!({"event":"property-change","name":"duration","data":100.0}),
            json!({"event":"property-change","name":"time-pos","data":0.0}),
            json!({"event":"playback-restart"}),
            json!({"event":"property-change","name":"path","data":"/other/private.mov"}),
            json!({"event":"property-change","name":"time-pos","data":70.0}),
            json!({"event":"playback-restart"}),
            json!({"event":"end-file","reason":"eof"}),
        ]
        .iter()
        .enumerate()
        {
            tracker.event(event, expected, "Chosen.mkv", 1000 * i as i64, &mut |o| {
                events.push(o)
            });
        }
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].state, Playback::Playing);
        assert_eq!(events[1].state, Playback::Stopped);
        assert!(
            events
                .iter()
                .all(|o| o.title == "Chosen.mkv" && o.position_ms == 0)
        );
    }

    #[test]
    fn timeline_conversion_and_jitter_do_not_fabricate_samples() {
        assert_eq!(millis(&json!(1.333333)), Some(1333));
        assert_eq!(millis(&json!(-1)), None);
        assert_eq!(millis(&Value::Null), None);
        let tracker = Tracker {
            last_delivery: Some((1, 0)),
            duration: 16_000,
            ..Default::default()
        };
        assert!(tracker.coalesce(1001, 1042));
        assert!(!tracker.coalesce(3001, 3042));
        assert!(!tracker.coalesce(10, 15900));
    }

    #[test]
    fn non_files_are_rejected_before_starting_the_player() {
        for path in [".", "https://invalid.local/file.mp4"] {
            assert_eq!(play_mpv(Path::new(path), |_| panic!()), Err(Error::File));
        }
    }
}

//! Platform-independent evidence boundaries shared by native adapters.
use miru_core::{Observation, Playback};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Store only the filename of an absolute path; never ingest a URL, query
/// string, credentials or art. Preserve legitimate titles like Fate/stay night.
pub(crate) fn title(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.contains("://")
        || raw.contains(char::is_control)
        || raw.to_ascii_lowercase().starts_with("file:")
    {
        return None;
    }
    let name = if raw.starts_with(['/', '\\'])
        || raw.contains(":\\")
        || raw.contains(":/")
        || raw.starts_with("./")
        || raw.starts_with("../")
        || raw.contains('\\')
    {
        raw.rsplit(['/', '\\']).next()?.trim()
    } else {
        raw
    };
    if name.is_empty() || name.contains("?") && name.contains('=') {
        return None;
    }
    let mut words = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty());
    if words.any(|s| {
        ["trailer", "teaser", "preview", "advertisement"]
            .iter()
            .any(|w| s.eq_ignore_ascii_case(w))
    }) || name.eq_ignore_ascii_case("ad")
        || name.eq_ignore_ascii_case("ads")
    {
        return None;
    }
    Some(name.to_owned())
}

/// Normalize relative to the start of the stream. Ignore contradictory ranges
/// instead of converting a wrapped negative position into completed playback.
#[cfg(any(windows, test))]
pub(crate) fn timeline(start: i64, position: i64, end: i64, units_per_ms: u64) -> (u64, u64) {
    let elapsed = position.saturating_sub(start).max(0) as u64 / units_per_ms;
    let duration = end.saturating_sub(start).max(0) as u64 / units_per_ms;
    if position < start || (end > start && position > end) {
        (0, 0)
    } else {
        (elapsed, duration)
    }
}

#[derive(Default)]
pub(crate) struct Session {
    last: Option<Observation>,
}

impl Session {
    pub(crate) fn playing(&self) -> bool {
        self.last
            .as_ref()
            .is_some_and(|o| o.state == Playback::Playing)
    }

    pub(crate) fn stop(&mut self, at_ms: i64, emit: &mut impl FnMut(Observation)) {
        if let Some(mut last) = self.last.take() {
            last.state = Playback::Stopped;
            last.at_ms = at_ms.max(last.at_ms.saturating_add(1));
            emit(last);
        }
    }

    /// Never extrapolate position based on a wall clock. Duplicate snapshots
    /// cannot advance coverage. A new item or a gap must not inherit the last
    /// item’s active session, even if a player reuses its transport object.
    pub(crate) fn push(&mut self, mut item: Observation, emit: &mut impl FnMut(Observation)) {
        if item.excluded || item.title.is_empty() || item.state == Playback::Stopped {
            self.stop(item.at_ms, emit);
            return;
        }
        if !(0.05..=16.0).contains(&item.rate) {
            item.rate = 1.0;
            if item.state == Playback::Playing {
                item.state = Playback::Seeking;
            }
        }
        // The same transport can keep its series title, duration and even
        // position while switching episodes. Check identity before deduping.
        if self.last.as_ref().is_some_and(|last| {
            last.title != item.title
                || last.source != item.source
                || last.series != item.series
                || last.season != item.season
                || last.episode != item.episode
        }) {
            self.stop(item.at_ms, emit);
        }
        if let Some(last) = self.last.as_ref() {
            if last.position_ms == item.position_ms
                && last.duration_ms == item.duration_ms
                && last.rate == item.rate
                && last.state == item.state
                // Refresh the core’s live-session lease even for players that
                // only publish positions on seeks. Never synthesize movement.
                && (item.state != Playback::Playing || item.at_ms - last.at_ms < 5_000)
            {
                return;
            }
            item.session.clone_from(&last.session);
            item.at_ms = item.at_ms.max(last.at_ms.saturating_add(1));
        } else {
            // A paused player discovered at startup is not evidence of viewing.
            if item.state != Playback::Playing {
                return;
            }
            static NEXT: AtomicU64 = AtomicU64::new(1);
            item.session = format!(
                "native-{}-{}-{}",
                std::process::id(),
                item.at_ms,
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
        }
        self.last = (item.state != Playback::Ended).then(|| item.clone());
        emit(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::{Action, Library};

    fn frame(at: i64, pos: u64, state: Playback) -> Observation {
        Observation {
            title: "Night Train S01E01".into(),
            source: "gsmtc:Test Player".into(),
            at_ms: at,
            position_ms: pos,
            duration_ms: 10_000,
            state,
            ..Observation::default()
        }
    }

    #[test]
    fn paths_are_reduced_and_links_and_promotions_filtered() {
        assert_eq!(
            title(r"C:\Users\local\private\Night Train S01E01.mkv").as_deref(),
            Some("Night Train S01E01.mkv")
        );
        assert_eq!(
            title(r"\\server\share\Movie.mp4").as_deref(),
            Some("Movie.mp4")
        );
        assert_eq!(
            title("/home/private/video.mkv").as_deref(),
            Some("video.mkv")
        );
        assert_eq!(
            title(" Fate/stay night ").as_deref(),
            Some("Fate/stay night")
        );
        for raw in [
            "",
            " ",
            "file:///private/secret",
            "https://invalid/x?token=private",
            "film?key=secret",
            "Video Trailer 2",
            "Sneak Preview",
            "Advertisement",
            "Ad",
            "Episode\nSecret",
        ] {
            assert_eq!(title(raw), None, "{raw}");
        }
    }

    #[test]
    fn tick_units_unknown_live_duration_and_invalid_ranges() {
        assert_eq!(
            timeline(10_000_000, 15_000_000, 90_000_000, 10_000),
            (500, 8_000)
        );
        assert_eq!(timeline(0, 62_000_000, 0, 10_000), (6_200, 0));
        assert_eq!(timeline(-10_000_000, -5_000_000, 0, 10_000), (500, 1_000));
        assert_eq!(timeline(0, -10, 100_000, 10_000), (0, 0));
        assert_eq!(timeline(0, 100_001, 100_000, 10_000), (0, 0));
        assert_eq!(timeline(0, i64::MIN, i64::MAX, 10_000), (0, 0));
    }

    #[test]
    fn startup_pause_does_not_create_history_or_extrapolate_a_frozen_position() {
        let mut session = Session::default();
        let mut events = Vec::new();
        for (at, state) in [
            (0, Playback::Paused),
            (1, Playback::Playing),
            (2, Playback::Playing),
            (5_001, Playback::Playing),
        ] {
            session.push(frame(at, 2_000, state), &mut |e| events.push(e));
        }
        assert!(session.playing());
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].at_ms, 1);
        assert_eq!(events[1].position_ms, 2_000);
        session.stop(now_ms(), &mut |o| events.push(o));
        session.stop(now_ms(), &mut |o| events.push(o));
        assert!(!session.playing());
        assert_eq!(events.len(), 3);
        assert_eq!(events[2].state, Playback::Stopped);
    }

    #[test]
    fn same_unicode_series_and_timeline_distinct_episodes_rotate_sessions() {
        use miru_core::MediaKind;
        let library = Library::memory().unwrap();
        let mut session = Session::default();
        let mut events = Vec::new();
        for (season, episode, at, pos) in [
            (1, 1, 1, 0),
            (1, 1, 2_001, 2_000),
            // An autoplaying player reuses its display title, source and
            // timeline. The new episode must not be treated as a duplicate.
            (1, 2, 2_002, 2_000),
            (1, 2, 3_002, 3_000),
            (2, 2, 3_003, 3_000),
        ] {
            let item = Observation {
                title: "星巡り ✨".into(),
                season: Some(season),
                episode: Some(episode),
                kind: MediaKind::Anime,
                ..frame(at, pos, Playback::Playing)
            };
            session.push(item, &mut |event| {
                library.observe(&event).unwrap();
                events.push(event);
            });
        }
        assert_eq!(events.len(), 7);
        for (first, stop, next) in [(0, 2, 3), (3, 5, 6)] {
            assert_eq!(events[stop].state, Playback::Stopped);
            assert_eq!(events[first].session, events[stop].session);
            assert_ne!(events[first].session, events[next].session);
            assert_eq!(events[next].state, Playback::Playing);
        }
        let mut rows = library.list().unwrap();
        rows.sort_by_key(|e| (e.season, e.episode));
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows.iter()
                .map(|e| (e.viewed_ms, e.playing))
                .collect::<Vec<_>>(),
            vec![(2_000, false), (1_000, false), (0, true)]
        );
        assert_eq!(library.events(0).unwrap().len(), 3);
    }

    #[test]
    fn parallel_slots_and_track_changes_get_distinct_sessions() {
        let mut events = vec![];
        let mut first = Session::default();
        let mut second = Session::default();
        let item = frame(20, 0, Playback::Playing);
        first.push(item.clone(), &mut |e| events.push(e));
        second.push(item.clone(), &mut |e| events.push(e));
        first.push(
            Observation {
                title: "Night Train S01E02".into(),
                ..item
            },
            &mut |e| events.push(e),
        );
        assert_eq!(events.len(), 4);
        assert_ne!(events[0].session, events[1].session);
        assert_eq!(events[2].session, events[0].session);
        assert_eq!(events[2].state, Playback::Stopped);
        assert!(events[2].at_ms > events[0].at_ms);
        assert_ne!(events[3].session, events[0].session);
        assert!(second.playing());
    }

    #[test]
    fn invalid_rates_and_exclusions_break_the_chain_without_leaking_the_new_title() {
        let mut session = Session::default();
        let mut events = vec![];
        session.push(frame(1, 0, Playback::Playing), &mut |e| events.push(e));
        for (at, rate) in [(2, -1.0), (3, f64::INFINITY), (4, f64::NAN)] {
            session.push(
                Observation {
                    rate,
                    ..frame(at, at as u64, Playback::Playing)
                },
                &mut |e| events.push(e),
            );
        }
        assert!(
            events[1..]
                .iter()
                .all(|o| o.state == Playback::Seeking && o.rate == 1.0)
        );
        session.push(
            Observation {
                excluded: true,
                title: "Sensitive".into(),
                ..frame(5, 0, Playback::Playing)
            },
            &mut |e| events.push(e),
        );
        assert!(events.iter().all(|e| e.title != "Sensitive"));
        assert_eq!(events.last().unwrap().state, Playback::Stopped);
    }

    #[test]
    fn feeds_real_core_without_crediting_pauses_or_seek_to_end() {
        let db = Library::memory().unwrap();
        let mut session = Session::default();
        let mut send = |sample: Observation| {
            db.observe(&sample).unwrap();
        };
        session.push(frame(1, 0, Playback::Playing), &mut send);
        assert!(db.list().unwrap()[0].playing);
        session.push(frame(2_001, 2_000, Playback::Paused), &mut send);
        session.push(frame(8_001, 2_000, Playback::Playing), &mut send);
        session.push(frame(8_101, 10_000, Playback::Ended), &mut send);
        let row = &db.list().unwrap()[0];
        assert_eq!(row.viewed_ms, 2_000);
        assert!(!row.watched);
        assert!(!row.playing);
        assert_eq!(db.events(0).unwrap().len(), 1);
    }

    #[test]
    fn actual_end_at_one_hundred_persists_exactly_one_completion() {
        let db = Library::memory().unwrap();
        db.set_threshold(100).unwrap();
        let mut session = Session::default();
        for (at, pos, status) in [
            (1, 0, Playback::Playing),
            (5_001, 5_000, Playback::Playing),
            (10_001, 10_000, Playback::Ended),
            (10_002, 10_000, Playback::Ended),
        ] {
            session.push(frame(at, pos, status), &mut |o| {
                db.observe(&o).unwrap();
            });
        }
        let row = &db.list().unwrap()[0];
        assert_eq!(row.viewed_ms, 10_000);
        assert!(row.watched);
        assert!(!row.playing);
        assert_eq!(
            db.events(0)
                .unwrap()
                .iter()
                .map(|e| e.action)
                .collect::<Vec<_>>(),
            vec![Action::Watching, Action::Watched]
        );
    }
}

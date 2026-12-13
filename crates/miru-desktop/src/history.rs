//! Local status journal, loaded on demand. An event is a snapshot, not an
//! interval: summing those snapshots would double count viewing coverage.
use crate::model::Model;
use jiff::{Timestamp, tz::TimeZone};
use miru_core::{Action, Entry, Event};

pub struct Record {
    pub event: Event,
    pub time: String,
}

impl Record {
    pub fn action(&self) -> &'static str {
        match self.event.action {
            Action::Watching => "Started watching",
            Action::Watched => "Marked watched",
            Action::Unwatched => "Marked unwatched",
        }
    }
}

fn timestamp(ms: i64, zone: &TimeZone) -> String {
    match Timestamp::from_millisecond(ms) {
        Ok(at) => at
            .to_zoned(zone.clone())
            .strftime("%Y-%m-%d  %H:%M:%S  %:z")
            .to_string(),
        Err(_) => "Unknown time".to_owned(),
    }
}

pub struct History {
    zone: TimeZone,
    journal: Vec<Record>,
    pub selected: Option<i64>,
}

impl History {
    pub fn open(model: &Model) -> miru_core::Result<Self> {
        let mut history = History {
            zone: TimeZone::try_system().unwrap_or(TimeZone::UTC),
            journal: Vec::new(),
            selected: None,
        };
        history.update(model)?;
        Ok(history)
    }

    pub fn update(&mut self, model: &Model) -> miru_core::Result<bool> {
        let cursor = self.journal.last().map_or(0, |r| r.event.id);
        let more = model.events_since(cursor)?;
        if more.is_empty() {
            return Ok(false);
        }
        self.journal.extend(more.into_iter().map(|event| Record {
            time: timestamp(event.at_ms, &self.zone),
            event,
        }));
        Ok(true)
    }

    /// Read last committed first. An older, delayed capture can be committed
    /// after a newer one; never discard or hide a row because of its timestamp.
    pub fn rows(&self) -> impl Iterator<Item = &Record> {
        self.journal
            .iter()
            .rev()
            .filter(|record| self.includes(record.event.media_id))
    }

    fn includes(&self, id: i64) -> bool {
        self.selected.is_none_or(|target| id == target)
    }

    pub fn stats(&self, titles: &[Entry]) -> Stats {
        let mut out = Stats::default();
        for item in titles.iter().filter(|item| self.includes(item.id)) {
            out.titles += 1;
            out.watched += usize::from(item.watched);
            out.viewed_ms += u128::from(item.viewed_ms);
        }
        out
    }
}

#[derive(Default)]
pub struct Stats {
    pub titles: usize,
    pub watched: usize,
    pub viewed_ms: u128,
}

impl Stats {
    pub fn coverage(&self) -> String {
        let secs = self.viewed_ms / 1000;
        format!("{}h {:02}m {:02}s", secs / 3600, secs / 60 % 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::{Library, Observation, Playback};

    #[test]
    fn journal_orders_by_commit_and_uses_local_offsets_without_panicking() {
        assert_eq!(timestamp(0, &TimeZone::UTC), "1970-01-01  00:00:00  +00:00");
        assert_eq!(timestamp(i64::MAX, &TimeZone::UTC), "Unknown time");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history.sqlite3");
        let writer = Library::open(&path).unwrap();
        let mut model = Model::open(&path).unwrap();
        let mut history = History::open(&model).unwrap();
        assert_eq!(history.rows().count(), 0);
        let first = writer.add("Lighthouse (2025)").unwrap();
        writer.set_position(first.id, 42_000).unwrap();
        writer.set_watched(first.id, true).unwrap();
        let mut sample = Observation {
            source: "fixture".into(),
            session: "second".into(),
            title: "The Lake S01E02".into(),
            duration_ms: 10_000,
            state: Playback::Playing,
            at_ms: 1_000,
            ..Default::default()
        };
        let second = writer.observe(&sample).unwrap().unwrap();
        sample.position_ms = 6_000;
        sample.at_ms += 6_000;
        writer.observe(&sample).unwrap();
        model.refresh().unwrap();
        assert!(history.update(&model).unwrap());
        assert!(!history.update(&model).unwrap());
        assert_eq!(
            history.rows().map(|r| r.event.media_id).collect::<Vec<_>>(),
            [second.id, second.id, first.id]
        );
        let stats = history.stats(&model.data.titles);
        assert_eq!(
            (stats.titles, stats.watched, stats.viewed_ms),
            (2, 2, 6_000)
        );
        writer.set_watched(second.id, false).unwrap();
        writer.start_rewatch(second.id).unwrap();
        model.refresh().unwrap();
        assert!(history.update(&model).unwrap());
        history.selected = Some(second.id);
        assert_eq!(history.rows().count(), 3);
        let latest = history.rows().next().unwrap();
        assert_eq!(
            (latest.event.action, latest.event.viewed_ms),
            (Action::Unwatched, 6_000)
        );
        let stats = history.stats(&model.data.titles);
        assert_eq!((stats.titles, stats.watched, stats.viewed_ms), (1, 0, 0));
    }

    #[test]
    fn coverage_totals_do_not_wrap_at_large_library_sizes() {
        let stats = Stats {
            viewed_ms: 2 * u128::from(u64::MAX),
            ..Default::default()
        };
        assert_eq!(stats.coverage(), "10248191152060h 51m 43s");
    }
}

//! Portable GSMTC scheduling and delivery rules.
use super::Error;
use crate::session::{Session, title};
use miru_core::{MediaKind, Observation, Playback, identify};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub(super) const MEDIA: u8 = 1;
pub(super) const PLAYBACK: u8 = 2;
pub(super) const TIMELINE: u8 = 4;

/// Short-lived WinRT fields. Never retain arbitrary subtitle or genre text
/// in the cache, storage, session key or external identifier.
#[derive(Default)]
pub(super) struct Metadata {
    pub title: String,
    pub subtitle: String,
    pub anime: bool,
}

pub(super) fn anime_genre(raw: &str) -> bool {
    let label = raw.trim();
    label.eq_ignore_ascii_case("anime") || label == "アニメ"
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Track {
    title: String,
    kind: MediaKind,
    season: Option<u32>,
    episode: Option<u32>,
}

impl Track {
    fn screened(raw: Metadata) -> Option<Self> {
        let name = title(&raw.title)?;
        let (season, episode) = subtitle_episode(&name, &raw.subtitle).unzip();
        Some(Self {
            title: name,
            kind: if raw.anime {
                MediaKind::Anime
            } else {
                MediaKind::Unknown
            },
            season: season.flatten(),
            episode,
        })
    }

    pub(super) fn observation(self) -> Observation {
        Observation {
            title: self.title,
            kind: self.kind,
            season: self.season,
            episode: self.episode,
            ..Observation::default()
        }
    }
}

/// The player may publish a series as Title and an explicit episode marker
/// as Subtitle. Let core interpret numbering. A conflicting subtitle never
/// overrides a numbered title, and a range cannot fit a single episode field.
fn subtitle_episode(name: &str, raw: &str) -> Option<(Option<u32>, u32)> {
    let marker = raw.trim();
    if !marker.starts_with(['s', 'S', 'e', 'E', '第'])
        || marker.contains(['/', '\\', '?', '#', '='])
        || title(marker).is_none()
    {
        return None;
    }
    let base = identify(name).ok()?;
    if base.episode.is_some() || base.kind == MediaKind::Movie {
        return None;
    }
    let numbered = identify(&format!("{} {marker}", base.title)).ok()?;
    if numbered.title != base.title || numbered.episode_end.is_some() {
        return None;
    }
    Some((numbered.season, numbered.episode?))
}

/// A title belongs to one selected Windows player, not its application.
#[derive(Default)]
pub(super) enum SlotTitle {
    #[default]
    Idle,
    // The selected player is playing but has not published a title yet.
    Pending,
    Known(Track),
}

impl SlotTitle {
    pub(super) fn active(&self, session: &Session, retry: bool) -> bool {
        // Do not depend on a second notification: a blank initial result
        // means there is not yet a playing Session to keep the timer alive.
        session.playing() || retry || matches!(self, Self::Pending)
    }

    pub(super) fn should_sample(
        &self,
        flags: u8,
        due: bool,
        session: &Session,
        retry: bool,
    ) -> bool {
        flags != 0 || (due && self.active(session, retry))
    }

    /// None from the provider means an explicitly excluded media type.
    pub(super) fn resolve(
        &mut self,
        state: Playback,
        fetch: impl FnOnce() -> Result<Option<Metadata>, Error>,
    ) -> Result<Option<Track>, Error> {
        if let Self::Known(name) = self {
            return Ok(Some(name.clone()));
        }
        *self = Self::Idle;
        if state != Playback::Playing {
            return Ok(None);
        }
        let Some(raw) = fetch()? else {
            return Ok(None);
        };
        if raw.title.trim().is_empty() {
            *self = Self::Pending;
            return Ok(None);
        }
        let name = Track::screened(raw);
        if let Some(name) = &name {
            *self = Self::Known(name.clone());
        }
        Ok(name)
    }
}

pub(super) fn stale(flags: &AtomicU8, stop: &AtomicBool) -> bool {
    // The worker fetched playback state before awaiting metadata. A status
    // or title change invalidates that snapshot. Leave the callback flags
    // queued so the next iteration reads the fresh state. Timeline-only
    // notifications must not starve active players that update frequently.
    flags.load(Ordering::Acquire) & (MEDIA | PLAYBACK) != 0 || stop.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::{Action, Library};
    use std::sync::mpsc::sync_channel;

    fn metadata(value: &str) -> Metadata {
        Metadata {
            title: value.to_string(),
            ..Metadata::default()
        }
    }

    #[test]
    fn selected_genre_keeps_a_unicode_release_on_the_anime_threshold() {
        let db = Library::memory().unwrap();
        db.set_threshold(50).unwrap();
        db.set_kind_threshold(MediaKind::Anime, Some(80)).unwrap();
        let mut slot = SlotTitle::default();
        let mut session = Session::default();
        for (position_ms, watched) in [(0, false), (6_000, false), (8_000, true)] {
            let track = slot
                .resolve(Playback::Playing, || {
                    assert_eq!(position_ms, 0, "a live slot must reuse its metadata");
                    Ok(Some(Metadata {
                        title: r"C:\private\星巡り S01E01.mkv".into(),
                        subtitle: "S01E09".into(),
                        anime: ["Drama", "アニメ"].into_iter().any(anime_genre),
                    }))
                })
                .unwrap()
                .unwrap();
            let sample = Observation {
                at_ms: position_ms as i64 + 1,
                source: "gsmtc:Fixture".into(),
                state: Playback::Playing,
                position_ms,
                duration_ms: 10_000,
                ..track.observation()
            };
            // A conflict must not override the numbered primary title.
            assert_eq!((sample.season, sample.episode), (None, None));
            assert_eq!(sample.title, "星巡り S01E01.mkv");
            session.push(sample, &mut |o| {
                let saved = db.observe(&o).unwrap().unwrap();
                assert_eq!(saved.title, "星巡り");
                assert_eq!((saved.season, saved.episode), (Some(1), Some(1)));
                assert_eq!(saved.kind, MediaKind::Anime);
                assert_eq!(saved.watched, watched);
            });
        }
        let events = db.events(0).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].action, Action::Watched);
        assert_eq!(events[1].viewed_ms, 8_000);
    }

    #[test]
    fn player_subtitle_separates_episodes_without_becoming_a_title_or_id() {
        let db = Library::memory().unwrap();
        let mut session = Session::default();
        let mut events = vec![];
        for (at_ms, subtitle) in [(1, "S01E01: first"), (100, "S01E02: next")] {
            // MediaPropertiesChanged clears only this selected slot's cache.
            let track = SlotTitle::default()
                .resolve(Playback::Playing, || {
                    Ok(Some(Metadata {
                        title: "星巡り ✨".into(),
                        subtitle: subtitle.into(),
                        anime: anime_genre(" ANiMe "),
                    }))
                })
                .unwrap()
                .unwrap();
            session.push(
                Observation {
                    at_ms,
                    source: "gsmtc:Fixture".into(),
                    state: Playback::Playing,
                    duration_ms: 10_000,
                    ..track.observation()
                },
                &mut |o| {
                    db.observe(&o).unwrap();
                    events.push(o);
                },
            );
        }
        assert_eq!(events.len(), 3);
        assert_eq!(events[1].state, Playback::Stopped);
        assert_ne!(events[0].session, events[2].session);
        for event in events {
            assert_eq!(event.source, "gsmtc:Fixture");
            assert_eq!(event.title, "星巡り ✨");
            assert!(!event.session.contains("星巡り") && !event.session.contains("S01E"));
        }
        let mut rows = db.list().unwrap();
        rows.sort_by_key(|entry| entry.episode);
        assert_eq!(
            rows.iter()
                .map(|e| (e.episode, e.playing))
                .collect::<Vec<_>>(),
            vec![(Some(1), false), (Some(2), true)]
        );
        assert!(
            rows.iter()
                .all(|e| e.season == Some(1) && e.kind == MediaKind::Anime && e.viewed_ms == 0)
        );
    }

    #[test]
    fn free_text_and_untrusted_or_ambiguous_subtitles_cannot_supply_numbers() {
        for label in ["Animation", "Japanese", "Anime news", ""] {
            assert!(!anime_genre(label));
        }
        for subtitle in [
            "",
            "2",
            "Anime",
            "1080p",
            "S01E02-E04",
            "S01E03 Trailer",
            "S01E02?token=private",
            "S01E02: https://invalid",
            "S01E02\nsecret",
            "Someone Else S01E02",
            "S01E03: /private/path",
        ] {
            let track = Track::screened(Metadata {
                title: "星巡り".into(),
                subtitle: subtitle.into(),
                anime: false,
            })
            .unwrap()
            .observation();
            assert_eq!(track.title, "星巡り");
            assert_eq!(track.kind, MediaKind::Unknown);
            assert_eq!((track.season, track.episode), (None, None), "{subtitle:?}");
        }
    }

    #[test]
    fn playing_before_title_is_ready_recovers_without_another_callback() {
        let db = Library::memory().unwrap();
        let mut slot = SlotTitle::default();
        let mut session = Session::default();
        let mut emit = |o: Observation| {
            db.observe(&o).unwrap();
        };
        for (at, flags, raw) in [
            (0, MEDIA, ""),
            (5_000, 0, "   "),
            (10_000, 0, "Train S01E01"),
        ] {
            let due = at != 0;
            assert!(
                slot.should_sample(flags, due, &session, false),
                "sample at {at}"
            );
            let name = slot
                .resolve(Playback::Playing, || Ok(Some(metadata(raw))))
                .unwrap();
            if let Some(track) = name {
                session.push(
                    Observation {
                        source: "gsmtc:Fixture".into(),
                        state: Playback::Playing,
                        at_ms: at,
                        position_ms: at as u64,
                        duration_ms: 20_000,
                        ..track.observation()
                    },
                    &mut emit,
                );
            } else {
                session.stop(at, &mut emit);
                assert!(db.list().unwrap().is_empty());
                assert!(!session.playing());
                assert!(
                    slot.active(&session, false),
                    "lost the only confirmation timer"
                );
                assert!(!slot.should_sample(0, false, &session, false));
            }
        }
        let rows = db.list().unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].playing);
        assert_eq!(
            rows[0].viewed_ms, 0,
            "unidentified playback is not credited"
        );
        assert_eq!(
            db.events(0)
                .unwrap()
                .iter()
                .map(|event| event.action)
                .collect::<Vec<_>>(),
            vec![Action::Watching]
        );
    }

    #[test]
    fn pending_lookup_wakes_on_events_but_pauses_and_stops_cancel_it() {
        let session = Session::default();
        for state in [Playback::Paused, Playback::Buffering, Playback::Stopped] {
            let mut slot = SlotTitle::Idle;
            assert!(
                slot.resolve(Playback::Playing, || Ok(Some(metadata(""))))
                    .unwrap()
                    .is_none()
            );
            for flags in [MEDIA, PLAYBACK, TIMELINE] {
                assert!(slot.should_sample(flags, false, &session, false));
            }
            assert_eq!(slot.resolve(state, || panic!("not playing")).unwrap(), None);
            assert!(!slot.active(&session, false));
            assert!(!slot.should_sample(0, true, &session, false));
        }
    }

    #[test]
    fn a_failed_lookup_still_retries_and_known_titles_are_reused() {
        let mut slot = SlotTitle::Idle;
        assert_eq!(
            slot.resolve(Playback::Playing, || Err(Error::Timeout)),
            Err(Error::Timeout)
        );
        assert!(slot.should_sample(0, true, &Session::default(), true));
        let expected = Track::screened(metadata("Train S01E01.mkv"));
        let title = slot
            .resolve(Playback::Playing, || {
                Ok(Some(metadata("/private/Train S01E01.mkv")))
            })
            .unwrap();
        assert_eq!(title, expected);
        for state in [Playback::Playing, Playback::Paused, Playback::Stopped] {
            assert_eq!(
                slot.resolve(state, || panic!("already identified"))
                    .unwrap(),
                expected
            );
        }
    }

    #[test]
    fn screened_metadata_never_arms_a_title_retry() {
        let session = Session::default();
        for raw in [None, Some("Trailer"), Some("https://invalid/?private")] {
            let mut slot = SlotTitle::Pending;
            let name = slot
                .resolve(Playback::Playing, || Ok(raw.map(metadata)))
                .unwrap();
            assert_eq!(name, None);
            assert!(!slot.active(&session, false));
            assert!(!slot.should_sample(0, true, &session, false));
        }
    }

    // A callback can run after GetPlaybackInfo says "Playing", while the
    // WinRT metadata operation is outstanding. Two rendezvous channels fix
    // this ordering without a Windows host, wall-clock sleeps or live media.
    fn race(active: bool, pending: u8, disable: bool) -> Vec<(String, Playback)> {
        let flags = AtomicU8::new(0);
        let stop = AtomicBool::new(false);
        let mut session = Session::default();
        let mut events = Vec::new();
        let mut emit = |o: Observation| events.push((o.title, o.state));
        let playing = Observation {
            source: "gsmtc:Fixture".into(),
            title: "Next".into(),
            state: Playback::Playing,
            at_ms: 2_000,
            ..Observation::default()
        };
        if active {
            session.push(
                Observation {
                    title: "Prior".into(),
                    at_ms: 1_000,
                    ..playing.clone()
                },
                &mut emit,
            );
        }
        let (requested, wait_for_request) = sync_channel(0);
        let (returned, wait_for_title) = sync_channel(0);
        std::thread::scope(|scope| {
            let flags = &flags;
            let stop = &stop;
            scope.spawn(move || {
                wait_for_request.recv().unwrap();
                flags.fetch_or(pending, Ordering::Release);
                stop.store(disable, Ordering::Release);
                returned.send(playing).unwrap();
            });
            requested.send(()).unwrap();
            let item = wait_for_title.recv().unwrap();
            if !stale(flags, stop) {
                session.push(item.clone(), &mut emit);
            }
            // The gate must not steal notifications from the worker.
            assert_eq!(flags.swap(0, Ordering::AcqRel), pending);
            if disable {
                session.stop(3_000, &mut emit);
            } else if pending & PLAYBACK != 0 {
                session.push(
                    Observation {
                        state: Playback::Paused,
                        at_ms: 3_000,
                        ..item
                    },
                    &mut emit,
                );
            }
        });
        events
    }

    #[test]
    fn disable_during_lookup_only_closes_the_already_active_title() {
        assert_eq!(
            race(true, 0, true),
            vec![
                ("Prior".into(), Playback::Playing),
                ("Prior".into(), Playback::Stopped)
            ]
        );
        assert!(race(false, 0, true).is_empty());
    }

    #[test]
    fn pause_while_waiting_for_a_title_does_not_create_watching_history() {
        assert!(race(false, PLAYBACK, false).is_empty());
    }

    #[test]
    fn existing_media_rejection_and_nonblocking_timeline_are_preserved() {
        assert!(race(false, MEDIA, false).is_empty());
        assert!(race(false, MEDIA | PLAYBACK | TIMELINE, false).is_empty());
        for pending in [0, TIMELINE] {
            assert_eq!(
                race(false, pending, false),
                vec![("Next".into(), Playback::Playing)]
            );
        }
    }
}

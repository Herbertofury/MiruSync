//! Portable GSMTC scheduling and delivery rules.
use super::Error;
use crate::session::{Session, title};
use miru_core::Playback;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub(super) const MEDIA: u8 = 1;
pub(super) const PLAYBACK: u8 = 2;
pub(super) const TIMELINE: u8 = 4;

/// A title belongs to one selected Windows player, not its application.
#[derive(Default)]
pub(super) enum SlotTitle {
    #[default]
    Idle,
    // The selected player is playing but has not published a title yet.
    Pending,
    Known(String),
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
        fetch: impl FnOnce() -> Result<Option<String>, Error>,
    ) -> Result<Option<String>, Error> {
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
        if raw.trim().is_empty() {
            *self = Self::Pending;
            return Ok(None);
        }
        let name = title(&raw);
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
    use miru_core::{Action, Library, Observation};
    use std::sync::mpsc::sync_channel;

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
                .resolve(Playback::Playing, || Ok(Some(raw.into())))
                .unwrap();
            if let Some(title) = name {
                session.push(
                    Observation {
                        title,
                        source: "gsmtc:Fixture".into(),
                        state: Playback::Playing,
                        at_ms: at,
                        position_ms: at as u64,
                        duration_ms: 20_000,
                        ..Observation::default()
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
                slot.resolve(Playback::Playing, || Ok(Some(String::new())))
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
        let expected = Some("Train S01E01.mkv".to_owned());
        let title = slot
            .resolve(Playback::Playing, || {
                Ok(Some("/private/Train S01E01.mkv".into()))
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
                .resolve(Playback::Playing, || Ok(raw.map(str::to_owned)))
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

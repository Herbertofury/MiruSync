//! Validate an asynchronous GSMTC result before publishing it to the session.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

pub(super) const MEDIA: u8 = 1;
pub(super) const PLAYBACK: u8 = 2;
pub(super) const TIMELINE: u8 = 4;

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
    use crate::session::Session;
    use miru_core::{Observation, Playback};
    use std::sync::mpsc::sync_channel;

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

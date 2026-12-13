use miru_core::{Action, Entry, Library, MediaKind, Observation, Playback::*};
use serde::Deserialize;

fn sample(at: i64, position: u64) -> Observation {
    Observation {
        at_ms: at,
        position_ms: position,
        duration_ms: 100_000,
        title: "Voyager S01E03".into(),
        source: "player".into(),
        session: "one".into(),
        state: Playing,
        ..Default::default()
    }
}

fn push(l: &Library, o: &Observation) -> Entry {
    l.observe(o).unwrap().unwrap()
}

fn log(l: &Library) -> Vec<Action> {
    l.events(0).unwrap().into_iter().map(|e| e.action).collect()
}

#[derive(Debug, Deserialize)]
struct Vector {
    duration_ms: u64,
    threshold: u8,
    intervals: Vec<[u64; 2]>,
    viewed_ms: u64,
    watched: bool,
}

#[test]
fn shared_hub_vectors_use_actual_observations() {
    let vectors: Vec<Vector> = serde_json::from_str(include_str!("coverage.json")).unwrap();
    for vector in vectors {
        let l = Library::memory().unwrap();
        l.set_threshold(vector.threshold).unwrap();
        for (i, &[start, end]) in vector.intervals.iter().enumerate() {
            let mut o = Observation {
                session: format!("pass-{i}"),
                duration_ms: vector.duration_ms,
                ..sample(0, start)
            };
            push(&l, &o);
            while o.position_ms < end {
                let step = (end - o.position_ms).min(5000);
                o.position_ms += step;
                o.at_ms += step as i64;
                push(&l, &o);
            }
        }
        let entries = l.list().unwrap();
        assert_eq!(entries.len(), 1);
        let entry = &entries[0];
        assert_eq!(
            (entry.viewed_ms, entry.watched),
            (vector.viewed_ms, vector.watched),
            "{vector:?}"
        );
        assert_eq!(
            log(&l).iter().filter(|&&a| a == Action::Watched).count(),
            usize::from(vector.watched)
        );
    }
}

#[test]
fn immediate_tracking_and_threshold_once_but_progress_continues() {
    let l = Library::memory().unwrap();
    assert_eq!(l.threshold().unwrap(), 50);
    let first = push(&l, &sample(0, 0));
    assert!(first.playing && first.watching && !first.watched);
    assert_eq!(log(&l), [Action::Watching]);
    for n in 1..=10 {
        let t = n * 10_000;
        let e = push(&l, &sample(t as i64, t));
        assert!(e.playing && e.watching);
        assert_eq!(e.watched, n >= 5);
        assert_eq!(e.viewed_ms, t);
    }
    assert_eq!(log(&l), [Action::Watching, Action::Watched]);
    assert_eq!(
        l.latest_completion(first.id).unwrap().unwrap().viewed_ms,
        50_000
    );
    assert_eq!(l.event(2).unwrap(), l.events(1).unwrap()[0]);
    let e = push(
        &l,
        &Observation {
            state: Stopped,
            ..sample(101_000, 0)
        },
    );
    assert_eq!(e.position_ms, 100_000);
    assert!(!e.playing && e.watched);
}

#[test]
fn discontinuities_are_not_watched() {
    let l = Library::memory().unwrap();
    assert!(
        l.observe(&Observation {
            state: Paused,
            ..sample(0, 0)
        })
        .unwrap()
        .is_none()
    );
    let mut o = sample(0, 0);
    let id = push(&l, &o).id;
    for (i, (state, pos)) in [
        (Playing, 100_000),
        (Seeking, 0),
        (Playing, 10_000),
        (Buffering, 10_500),
        (Playing, 11_000),
        (Paused, 11_500),
        (Paused, 70_000),
        (Playing, 80_000),
        (Ended, 100_000),
    ]
    .into_iter()
    .enumerate()
    {
        o.at_ms = (i + 1) as i64 * 1000;
        o.state = state;
        o.position_ms = pos;
        push(&l, &o);
    }
    assert!(l.observe(&o).unwrap().is_none());
    assert!(l.observe(&sample(1000, 500)).unwrap().is_none());
    assert_eq!(l.get(id).unwrap().viewed_ms, 500);
    assert_eq!(log(&l), [Action::Watching]);
    assert!(!l.get(id).unwrap().playing);
}

#[test]
fn gap_and_rate_change_use_previous_rate() {
    let l = Library::memory().unwrap();
    push(&l, &sample(0, 0));
    push(
        &l,
        &Observation {
            rate: 2.0,
            ..sample(5_000, 5_000)
        },
    );
    let fast = push(
        &l,
        &Observation {
            rate: 0.5,
            ..sample(10_000, 15_000)
        },
    );
    assert_eq!(fast.viewed_ms, 15_000);
    assert_eq!(push(&l, &sample(20_000, 20_000)).viewed_ms, 20_000);
    assert_eq!(push(&l, &sample(80_000, 80_000)).viewed_ms, 20_000);
    let bad = Observation {
        rate: f64::NAN,
        ..sample(81_000, 81_000)
    };
    assert!(l.observe(&bad).is_err());
}

#[test]
fn next_episode_and_concurrent_sources_keep_distinct_sessions() {
    let l = Library::memory().unwrap();
    let first = push(&l, &sample(0, 0));
    let other = |at, pos| Observation {
        source: "second".into(),
        ..sample(at, pos)
    };
    push(&l, &other(1, 10_000));
    push(&l, &sample(5_000, 5_000));
    let next = push(
        &l,
        &Observation {
            title: "Voyager S01E04".into(),
            ..sample(6_000, 6_000)
        },
    );
    assert_ne!(first.id, next.id);
    assert_eq!(next.viewed_ms, 0);
    assert_eq!(push(&l, &other(5_001, 15_000)).viewed_ms, 10_000);
    assert!(l.get(first.id).unwrap().playing);
    assert!(
        l.observe(&Observation {
            state: Stopped,
            ..sample(7_000, 0)
        })
        .unwrap()
        .is_none()
    );
    assert!(l.get(next.id).unwrap().playing);
    assert_eq!(l.list().unwrap().len(), 2);
}

#[test]
fn overrides_manual_undo_and_explicit_rewatch() {
    let l = Library::memory().unwrap();
    assert!(l.set_threshold(0).is_err());
    assert!(l.set_threshold(101).is_err());
    l.set_kind_threshold(MediaKind::Television, Some(10))
        .unwrap();
    l.set_source_threshold("player", Some(5)).unwrap();
    let item = push(&l, &sample(0, 0));
    assert!(push(&l, &sample(5_000, 5_000)).watched);
    l.set_watched(item.id, false).unwrap();
    assert!(!push(&l, &sample(10_000, 10_000)).watched);
    l.set_source_threshold("player", None).unwrap();
    l.start_rewatch(item.id).unwrap();
    push(&l, &sample(11_000, 0));
    assert!(!push(&l, &sample(16_000, 5_000)).watched);
    assert!(push(&l, &sample(21_000, 10_000)).watched);
    assert_eq!(
        log(&l),
        [
            Action::Watching,
            Action::Watched,
            Action::Unwatched,
            Action::Watching,
            Action::Watched
        ]
    );
}

#[test]
fn exclusions_and_pause_break_the_anchor() {
    let l = Library::memory().unwrap();
    let id = push(&l, &sample(0, 0)).id;
    l.set_paused(true).unwrap();
    assert!(l.observe(&sample(1000, 1000)).unwrap().is_none());
    l.set_paused(false).unwrap();
    push(&l, &sample(2000, 2000));
    l.set_source_ignored("player", true).unwrap();
    assert!(l.observe(&sample(3000, 3000)).unwrap().is_none());
    l.set_source_ignored("player", false).unwrap();
    push(&l, &sample(4000, 4000));
    l.set_title_ignored("Voyager S1E3", true).unwrap();
    assert!(l.observe(&sample(5000, 5000)).unwrap().is_none());
    l.set_title_ignored("Voyager S1E3", false).unwrap();
    push(&l, &sample(6000, 6000));
    assert!(
        l.observe(&Observation {
            title: "private".into(),
            excluded: true,
            ..sample(7000, 7000)
        })
        .unwrap()
        .is_none()
    );
    push(&l, &sample(8000, 8000));
    assert_eq!(l.get(id).unwrap().viewed_ms, 0);
    assert_eq!(l.list().unwrap().len(), 1);
}

#[test]
fn live_lease_and_active_thresholds_disambiguate_concurrent_players() {
    let l = Library::memory().unwrap();
    assert_eq!(l.next_playback_expiry_ms().unwrap(), None);
    let item = l.add("Voyager S01E03").unwrap();
    assert_eq!(l.effective_threshold(item.id).unwrap(), Some(50));
    l.set_kind_threshold(MediaKind::Television, Some(75))
        .unwrap();
    l.set_source_threshold("player", Some(25)).unwrap();
    assert_eq!(l.effective_threshold(item.id).unwrap(), Some(75));
    push(&l, &sample(0, 0));
    assert!((1..=15_001).contains(&l.next_playback_expiry_ms().unwrap().unwrap()));
    assert_eq!(l.effective_threshold(item.id).unwrap(), Some(25));
    push(
        &l,
        &Observation {
            source: "alt".into(),
            ..sample(1, 0)
        },
    );
    assert_eq!(l.effective_threshold(item.id).unwrap(), None);
    push(
        &l,
        &Observation {
            state: Paused,
            ..sample(2, 1)
        },
    );
    assert_eq!(l.effective_threshold(item.id).unwrap(), Some(75));
    l.set_paused(true).unwrap();
    assert_eq!(l.next_playback_expiry_ms().unwrap(), None);
    assert!(l.effective_threshold(item.id + 1).is_err());
}

#[test]
fn explicit_unignore_only_unblocks_its_own_confirmed_aliases() {
    let l = Library::memory().unwrap();
    let id = push(&l, &sample(0, 0)).id;
    let other = l.add("Voyager S01E04").unwrap().id;
    l.rename(id, "Corrected S01E03").unwrap();
    l.set_entry_ignored(id, true).unwrap();
    l.set_entry_ignored(other, true).unwrap();
    assert!(!l.get(id).unwrap().playing);
    assert!(l.observe(&sample(1_000, 1_000)).unwrap().is_none());
    assert!(l.is_title_ignored(id).unwrap());
    l.set_entry_ignored(id, false).unwrap();
    assert!(!l.is_title_ignored(id).unwrap());
    assert!(l.is_title_ignored(other).unwrap());
    let resumed = push(&l, &sample(2_000, 2_000));
    assert_eq!(resumed.id, id);
    assert_eq!(resumed.viewed_ms, 0);
}

#[test]
fn invalid_capture_breaks_evidence_before_resuming() {
    let l = Library::memory().unwrap();
    let id = push(&l, &sample(0, 0)).id;
    assert!(
        l.observe(&Observation {
            rate: f64::NAN,
            ..sample(5000, 5000)
        })
        .is_err()
    );
    assert!(!l.get(id).unwrap().playing);
    let next = push(&l, &sample(10000, 10000));
    assert_eq!(next.viewed_ms, 0);
    assert!(
        l.observe(&Observation {
            title: "Episode 7".into(),
            ..sample(11000, 11000)
        })
        .is_err()
    );
    assert_eq!(push(&l, &sample(12000, 12000)).viewed_ms, 0);
}

#[test]
fn delayed_parallel_capture_contributes_evidence_but_not_an_old_bookmark() {
    let l = Library::memory().unwrap();
    push(&l, &sample(0, 0));
    push(
        &l,
        &Observation {
            source: "second".into(),
            ..sample(8000, 50000)
        },
    );
    let e = push(&l, &sample(5000, 5000));
    assert_eq!(e.viewed_ms, 5000);
    assert_eq!(e.position_ms, 50000);
    assert_eq!(push(&l, &sample(9000, 9000)).position_ms, 9000);
}

#[test]
fn randomized_interval_merges_match_a_millisecond_oracle() {
    let l = Library::memory().unwrap();
    let mut seen = vec![false; 10000];
    let mut seed = 42u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize
    };
    let mut item = Observation {
        duration_ms: 10000,
        ..sample(0, 0)
    };
    push(&l, &item);
    for _ in 0..300 {
        let start = random() % 9999;
        let end = (start + 1 + random() % 150).min(seen.len());
        item.at_ms += 1;
        item.state = Seeking;
        item.position_ms = start as u64;
        push(&l, &item);
        item.at_ms += 1;
        item.state = Playing;
        push(&l, &item);
        item.at_ms += (end - start) as i64;
        item.position_ms = end as u64;
        seen[start..end].fill(true);
        let e = push(&l, &item);
        let expected = seen.iter().filter(|&&x| x).count() as u64;
        assert_eq!(e.viewed_ms, expected);
        assert_eq!(e.watched, expected >= 5000);
    }
    assert_eq!(log(&l), [Action::Watching, Action::Watched]);
}

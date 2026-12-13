use super::*;
use crate::{http::Response, now};
use miru_core::{Observation, Playback};
use tempfile::tempdir;
use zeroize::Zeroizing;

const TITLE: &str = "Private synthetic series - 07";
const ACCOUNT: i64 = 42;
const SERIES: i64 = 101;

thread_local! {
    static START: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

fn sample(ms: i64) -> Observation {
    // Compress the fixture's 10-second timeline to 100 ms. Use a logical
    // clock anchored just after consent, not an old replay or future sample.
    let position = ms / 100;
    let at = START.get() + position;
    let wait = at - now().unwrap();
    if wait > 0 {
        std::thread::sleep(std::time::Duration::from_millis(wait as u64));
    }
    Observation {
        source: "player-fixture".into(),
        session: "session-fixture".into(),
        title: TITLE.into(),
        state: Playback::Playing,
        duration_ms: 100,
        position_ms: position as u64,
        at_ms: at,
        ..Default::default()
    }
}

fn scoped(library: &Library, id: i64, ms: i64) -> Entry {
    library.observe_for_anime(id, &sample(ms)).unwrap().unwrap()
}

fn arm(bridge: &mut Bridge<'_>) -> i64 {
    let id = bridge.library.add(TITLE).unwrap().id;
    bridge.enable_anime(ACCOUNT, id, SERIES, 7).unwrap();
    START.set(now().unwrap());
    id
}

fn finish(bridge: &mut Bridge<'_>, id: i64) -> Proposal {
    assert!(!scoped(bridge.library, id, 0).watched);
    assert!(bridge.stage_anime(ACCOUNT, id).unwrap().is_none());
    assert!(scoped(bridge.library, id, 5_000).watched);
    bridge.stage_anime(ACCOUNT, id).unwrap().unwrap()
}

fn no_send(_: &Proposal) -> Result<Response> {
    panic!("unexpected write")
}

#[test]
fn only_exact_fresh_anime_and_numeric_account_can_be_armed() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = lib.add(TITLE).unwrap().id;
    for (account, media, simkl_id, episode) in [
        (0, id, 101, 7),
        (42, -1, 101, 7),
        (42, id, -2, 7),
        (42, id, 101, 0),
        (42, id, 101, 8),
    ] {
        assert!(b.enable_anime(account, media, simkl_id, episode).is_err());
    }
    for item in [
        "Film (2021)",
        "Ordinary S01E07",
        "Other - 07-08",
        "Special OVA 07",
        "No episode",
    ] {
        let entry = lib.add(item).unwrap();
        assert!(matches!(
            b.enable_anime(ACCOUNT, entry.id, SERIES, 7),
            Err(Error::Unresolved)
        ));
    }
    let later = lib.add("Wrong season S02E07").unwrap();
    lib.set_kind(later.id, MediaKind::Anime).unwrap();
    assert!(matches!(
        b.enable_anime(ACCOUNT, later.id, SERIES, 7),
        Err(Error::Unresolved)
    ));
    assert!(lib.observe_for_anime(id, &sample(0)).is_err());
    arm(&mut b);
    assert!(matches!(
        b.enable_anime(9, id, SERIES, 7),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        b.enable_anime(ACCOUNT, id, 111, 7),
        Err(Error::Conflict)
    ));
    assert!(b.stage_anime(9, id).is_err());
    assert!(b.disable_anime(9, id).is_err());
    assert!(b.deliveries(ACCOUNT).unwrap().is_empty());
}

#[test]
fn scoped_identity_discards_unrelated_titles_and_breaks_continuity() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    scoped(&lib, id, 0);
    for (i, title) in [
        "Another series - 07",
        "Private synthetic series - 08",
        "Unrelated movie (2024)",
        "Private synthetic series - 07-08",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let mut other = sample(100 + i as i64);
        other.title = title.into();
        assert!(lib.observe_for_anime(id, &other).unwrap().is_none());
    }
    assert_eq!(lib.list().unwrap().len(), 1);
    assert_eq!(lib.events(0).unwrap().len(), 1);
    assert_eq!(scoped(&lib, id, 5000).viewed_ms, 0);
    assert!(b.stage_anime(ACCOUNT, id).unwrap().is_none());
    assert!(scoped(&lib, id, 10_000).watched);
    let proposal = b.stage_anime(ACCOUNT, id).unwrap().unwrap();
    assert_eq!(proposal.episode, Some((1, 7)));
    assert_eq!(proposal.event.action, Action::Watched);
    assert_eq!(proposal.event.viewed_ms, 50);
    assert_eq!(proposal.endpoint(), "/sync/history");
    assert_eq!(proposal.simkl_id(), SERIES);
}

#[test]
fn a_seek_pause_and_duplicate_are_not_a_second_watch() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    scoped(&lib, id, 0);
    let mut pause = sample(1000);
    pause.state = Playback::Paused;
    lib.observe_for_anime(id, &pause).unwrap();
    assert!(lib.observe_for_anime(id, &pause).unwrap().is_none());
    let mut jump = sample(1100);
    jump.position_ms = 99;
    assert!(!lib.observe_for_anime(id, &jump).unwrap().unwrap().watched);
    assert!(b.stage_anime(ACCOUNT, id).unwrap().is_none());
    assert!(b.deliveries(ACCOUNT).unwrap().is_empty());
    assert!(!scoped(&lib, id, 2000).watched);
    assert!(scoped(&lib, id, 7000).watched);
    assert!(lib.observe_for_anime(id, &sample(8000)).unwrap().is_none());
    for _ in 0..3 {
        assert!(b.stage_anime(ACCOUNT, id).unwrap().is_some());
    }
    assert_eq!(b.deliveries(ACCOUNT).unwrap().len(), 1);
}

#[test]
fn prior_manual_unwatched_replayed_ordinary_and_rewatch_events_never_qualify() {
    for scenario in 0..7 {
        let lib = Library::memory().unwrap();
        let mut b = Bridge::open(&lib, ":memory:").unwrap();
        let id = lib.add(TITLE).unwrap().id;
        if scenario == 0 {
            lib.set_watched(id, true).unwrap();
            assert!(b.enable_anime(ACCOUNT, id, SERIES, 7).is_err());
            lib.set_watched(id, false).unwrap();
            assert!(b.enable_anime(ACCOUNT, id, SERIES, 7).is_err());
        } else {
            arm(&mut b);
            match scenario {
                1 => {
                    lib.set_watched(id, true).unwrap();
                }
                2 => {
                    lib.replay_observations([&sample(0), &sample(5000)])
                        .unwrap();
                }
                3 => {
                    lib.observe(&sample(0)).unwrap();
                    lib.observe(&sample(5000)).unwrap();
                }
                4 => {
                    scoped(&lib, id, 0);
                    scoped(&lib, id, 5000);
                    lib.start_rewatch(id).unwrap();
                }
                5 => {
                    scoped(&lib, id, 0);
                    scoped(&lib, id, 5000);
                    lib.set_watched(id, false).unwrap();
                    lib.set_watched(id, true).unwrap();
                }
                _ => {
                    lib.replay_observations([&sample(0), &sample(1000)])
                        .unwrap();
                    assert!(lib.observe_for_anime(id, &sample(5000)).is_err());
                }
            }
        }
        assert!(b.stage_anime(ACCOUNT, id).is_err(), "scenario {scenario}");
        assert!(b.deliveries(ACCOUNT).unwrap().is_empty());
    }
}

#[test]
fn durable_queue_survives_restart_but_authority_does_not() {
    let d = tempdir().unwrap();
    let db = d.path().join("library.sqlite");
    let queue = d.path().join("queue.sqlite");
    let (media, event) = {
        let lib = Library::open(&db).unwrap();
        let mut first = Bridge::open(&lib, &queue).unwrap();
        let media = arm(&mut first);
        let p = finish(&mut first, media);
        let mut second = Bridge::open(&lib, &queue).unwrap();
        let p2 = second.stage_anime(ACCOUNT, media).unwrap().unwrap();
        assert_eq!(p.event(), p2.event());
        assert_eq!(first.deliveries(ACCOUNT).unwrap().len(), 1);
        (media, p.event().id)
    };
    let lib = Library::open(&db).unwrap();
    let mut reopened = Bridge::open(&lib, &queue).unwrap();
    assert!(matches!(
        reopened.stage_anime(ACCOUNT, media),
        Err(Error::Stale)
    ));
    let p = reopened.preview(event, SERIES).unwrap();
    assert!(matches!(
        reopened.deliver_scoped(ACCOUNT, &p, true, no_send),
        Err(Error::Stale)
    ));
    reopened.ready(ACCOUNT, &p).unwrap();
    assert_eq!(reopened.deliveries(ACCOUNT).unwrap()[0].attempts, 0);
    let unrelated = Library::memory().unwrap();
    let other = Bridge::open(&unrelated, &queue).unwrap();
    assert!(other.deliveries(ACCOUNT).unwrap().is_empty());
    let data = std::fs::read(queue).unwrap();
    for value in [
        "Private synthetic",
        "player-fixture",
        "session-fixture",
        "watched_at",
        "Bearer",
    ] {
        assert!(!String::from_utf8_lossy(&data).contains(value));
    }
}

#[test]
fn automatic_consent_never_adopts_a_manual_row_even_for_the_same_event() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    scoped(&lib, id, 0);
    scoped(&lib, id, 5000);
    let event = lib.latest_completion(id).unwrap().unwrap().id;
    let manual = b.preview(event, SERIES).unwrap();
    b.stage(ACCOUNT, &manual).unwrap();
    assert!(matches!(b.stage_anime(ACCOUNT, id), Err(Error::Conflict)));
    assert!(b.deliver_scoped(ACCOUNT, &manual, true, no_send).is_err());
    b.disable_anime(ACCOUNT, id).unwrap();
    b.ready(ACCOUNT, &manual).unwrap();
}

#[test]
fn another_window_can_revoke_without_retargeting_or_exposing_private_content() {
    let dir = tempdir().unwrap();
    let queue = dir.path().join("queue.sqlite");
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, &queue).unwrap();
    let mut other = Bridge::open(&lib, &queue).unwrap();
    let id = arm(&mut b);
    let p = finish(&mut b, id);
    lib.set_paused(true).unwrap();
    assert!(matches!(
        b.deliver_scoped(ACCOUNT, &p, true, no_send),
        Err(Error::Private)
    ));
    lib.set_paused(false).unwrap();
    lib.set_entry_ignored(id, true).unwrap();
    assert!(matches!(
        b.deliver_scoped(ACCOUNT, &p, true, no_send),
        Err(Error::Private)
    ));
    lib.set_entry_ignored(id, false).unwrap();
    lib.set_source_ignored("player-fixture", true).unwrap();
    assert!(matches!(
        b.deliver_scoped(ACCOUNT, &p, true, no_send),
        Err(Error::Stale)
    ));
    lib.set_source_ignored("player-fixture", false).unwrap();
    other.disable_anime(ACCOUNT, id).unwrap();
    assert!(b.deliver_scoped(ACCOUNT, &p, true, no_send).is_err());
    let row = b.deliveries(ACCOUNT).unwrap().pop().unwrap();
    assert_eq!((row.state, row.attempts), (State::Cancelled, 0));
}

#[test]
fn renamed_or_manually_rematched_row_never_regains_authority() {
    for rename in [true, false] {
        let lib = Library::memory().unwrap();
        let mut b = Bridge::open(&lib, ":memory:").unwrap();
        let id = arm(&mut b);
        let p = finish(&mut b, id);
        if rename {
            lib.rename(id, "Changed title - 07").unwrap();
        } else {
            let replacement = b.preview(p.event.id, 999).unwrap();
            b.rematch(ACCOUNT, SERIES, &replacement).unwrap();
            b.rematch(ACCOUNT, 999, &p).unwrap();
            b.ready(ACCOUNT, &p).unwrap();
        }
        assert!(b.deliver_scoped(ACCOUNT, &p, true, no_send).is_err());
        assert_eq!(b.deliveries(ACCOUNT).unwrap()[0].attempts, 0);
    }
}

#[test]
fn throttle_prevents_attempt_and_unknown_or_deferred_never_automatically_retry() {
    for (code, state) in [
        (500, State::Unknown),
        (429, State::Deferred),
        (401, State::NeedsAuth),
        (422, State::Rejected),
    ] {
        let lib = Library::memory().unwrap();
        let mut b = Bridge::open(&lib, ":memory:").unwrap();
        let id = arm(&mut b);
        let p = finish(&mut b, id);
        let until = now().unwrap() + 60_000;
        b.db.execute("INSERT INTO throttle VALUES(?,?)", (ACCOUNT, until))
            .unwrap();
        assert!(
            matches!(b.deliver_scoped(ACCOUNT,&p,true,no_send), Err(Error::Cooldown(x)) if x==until)
        );
        assert_eq!(b.deliveries(ACCOUNT).unwrap()[0].attempts, 0);
        b.db.execute("UPDATE throttle SET until_ms=0", []).unwrap();
        let result = b
            .deliver_scoped(ACCOUNT, &p, true, |curr| {
                assert_eq!(curr.event(), p.event());
                Ok(Response {
                    status: code,
                    retry_after: Some(60),
                    bytes: Zeroizing::new(b"{}".to_vec()),
                })
            })
            .unwrap();
        assert_eq!(result, state);
        assert!(b.stage_anime(ACCOUNT, id).is_err());
        let before = b.deliveries(ACCOUNT).unwrap();
        assert_eq!(before[0].attempts, 1);
        b.db.execute("UPDATE throttle SET until_ms=0", []).unwrap();
        assert!(b.deliver_scoped(ACCOUNT, &p, true, no_send).is_err());
        b.disable_anime(ACCOUNT, id).unwrap();
        assert_eq!(b.deliveries(ACCOUNT).unwrap(), before);
    }
}

#[test]
fn finish_detaches_the_pass_preserving_pending_delivery_and_allows_next_episode() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    let p = finish(&mut b, id);
    let before = b.deliveries(ACCOUNT).unwrap();
    b.finish_anime(ACCOUNT, id).unwrap();
    assert!(lib.observe_for_anime(id, &sample(6000)).is_err());
    assert!(b.deliver_scoped(ACCOUNT, &p, true, no_send).is_err());
    b.ready(ACCOUNT, &p).unwrap();
    let next = lib.add("Private synthetic series - 08").unwrap();
    b.enable_anime(ACCOUNT, next.id, SERIES, 8).unwrap();
    assert!(b.finish_anime(ACCOUNT, id).is_err());
    assert!(b.stage_anime(ACCOUNT, next.id).unwrap().is_none());
    assert_eq!(before, b.deliveries(ACCOUNT).unwrap());
}

#[test]
fn alias_cannot_override_a_different_episode_or_conflicting_source_metadata() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    lib.add_alias(id, "Alternate - 07").unwrap();
    lib.add_alias(id, "Alternate - 08").unwrap();
    let mut obs = sample(0);
    obs.title = "Alternate - 08".into();
    assert!(lib.observe_for_anime(id, &obs).unwrap().is_none());
    obs.episode = Some(7);
    assert!(lib.observe_for_anime(id, &obs).unwrap().is_none());
    obs.title = "Alternate - 07".into();
    assert_eq!(lib.observe_for_anime(id, &obs).unwrap().unwrap().id, id);
    let mut other = sample(5000);
    other.source = "other-player".into();
    assert!(lib.observe_for_anime(id, &other).unwrap().is_none());
    assert!(b.stage_anime(ACCOUNT, id).unwrap().is_none());
    assert!(scoped(&lib, id, 5000).watched);
    assert!(b.stage_anime(ACCOUNT, id).unwrap().is_some());
}

#[test]
fn old_queue_upgrade_preserves_uncertainty_and_throttle_without_granting_consent() {
    let d = tempdir().unwrap();
    let queue = d.path().join("legacy.sqlite");
    let lib = Library::memory().unwrap();
    {
        let db = Connection::open(&queue).unwrap();
        db.pragma_update(None, "application_id", super::super::APP)
            .unwrap();
        db.execute_batch(
            "CREATE TABLE delivery(library TEXT, account INTEGER, event INTEGER,
            simkl_id INTEGER, fingerprint BLOB, state INTEGER, attempts INTEGER, retry_at INTEGER,
            PRIMARY KEY(library,account,event)) STRICT;
            CREATE TABLE throttle(account INTEGER PRIMARY KEY, until_ms INTEGER NOT NULL) STRICT;
            INSERT INTO throttle VALUES(42,5000000000000);
            PRAGMA user_version=1;",
        )
        .unwrap();
        db.execute(
            "INSERT INTO delivery VALUES(?,42,9,101,zeroblob(32),2,3,0)",
            [lib.library_id().unwrap()],
        )
        .unwrap();
    }
    let mut b = Bridge::open(&lib, &queue).unwrap();
    let row = b.deliveries(ACCOUNT).unwrap().pop().unwrap();
    assert_eq!((row.state, row.attempts), (State::Unknown, 3));
    assert!(matches!(
        super::super::cooldown(&b.db, ACCOUNT, 1),
        Err(Error::Cooldown(5_000_000_000_000))
    ));
    assert!(matches!(b.stage_anime(ACCOUNT, 1), Err(Error::NotPending)));
    assert_eq!(
        b.db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn failed_consent_write_leaves_no_scoped_observer_or_delivery() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = lib.add(TITLE).unwrap().id;
    b.db.execute_batch(
        "CREATE TEMP TRIGGER fail_insert BEFORE INSERT ON anime_consent
        BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        b.enable_anime(ACCOUNT, id, SERIES, 7),
        Err(Error::Storage(_))
    ));
    assert!(lib.observe_for_anime(id, &sample(0)).is_err());
    assert!(b.deliveries(ACCOUNT).unwrap().is_empty());
}

#[test]
fn a_success_receipt_never_grants_a_second_attempt() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    let p = finish(&mut b, id);
    let state = b
        .deliver_scoped(ACCOUNT, &p, true, |_| {
            Ok(Response {
                status: 201,
                retry_after: None,
                bytes: Zeroizing::new(
                    serde_json::to_vec(&serde_json::json!({
                        "added":{"movies":0,"shows":0,"episodes":1,
                            "statuses":[{"request":{"ids":{"simkl":101},"type":"anime"},
                                "response":{"simkl_type":"anime","status":"watching"}}]},
                        "not_found":{"movies":[],"shows":[],"episodes":[],"anime":[]}
                    }))
                    .unwrap(),
                ),
            })
        })
        .unwrap();
    assert_eq!(state, State::Acknowledged);
    assert!(b.stage_anime(ACCOUNT, id).is_err());
    assert!(b.deliver_scoped(ACCOUNT, &p, true, no_send).is_err());
    b.finish_anime(ACCOUNT, id).unwrap();
    let row = b.deliveries(ACCOUNT).unwrap().pop().unwrap();
    assert_eq!((row.state, row.attempts), (State::Acknowledged, 1));
}

#[test]
fn historical_and_future_samples_never_enter_the_journal_or_poison_the_clock() {
    let lib = Library::memory().unwrap();
    let mut b = Bridge::open(&lib, ":memory:").unwrap();
    let id = arm(&mut b);
    for delta in [-60_000, 60_000] {
        let mut old = sample(0);
        old.at_ms += delta;
        assert!(lib.observe_for_anime(id, &old).unwrap().is_none());
    }
    assert!(lib.events(0).unwrap().is_empty());
    assert!(b.stage_anime(ACCOUNT, id).unwrap().is_none());
    assert!(b.deliveries(ACCOUNT).unwrap().is_empty());
    assert_eq!(finish(&mut b, id).event.action, Action::Watched);
}

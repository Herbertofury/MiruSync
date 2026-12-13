use super::*;
use crate::http::Response;
use miru_core::{Observation, Playback};
use serde_json::json;
use tempfile::tempdir;
use zeroize::Zeroizing;

const MOVIE: &str = include_str!("../../tests/fixtures/movie-201.json");
const EPISODE: &str = include_str!("../../tests/fixtures/episode-201.json");
const START: &str = include_str!("../../tests/fixtures/start-201.json");

fn response(status: u16, body: &str, retry_after: Option<u64>) -> Result<Response> {
    Ok(Response {
        status,
        retry_after,
        bytes: Zeroizing::new(body.as_bytes().to_vec()),
    })
}

fn watched(library: &Library, name: &str) -> i64 {
    let item = library.add(name).unwrap();
    library.set_watched(item.id, true).unwrap();
    library.latest_completion(item.id).unwrap().unwrap().id
}

#[test]
fn production_observations_to_live_start_and_one_episode_at_fifty_percent() {
    let library = Library::memory().unwrap();
    let mut sample = Observation {
        source: "fixture".into(),
        session: "first".into(),
        title: "Sample S02E03".into(),
        at_ms: now().unwrap() - 5000,
        state: Playback::Playing,
        duration_ms: 10_000,
        ..Default::default()
    };
    library.observe(&sample).unwrap().unwrap();
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let first = library.events(0).unwrap()[0].id;
    let live = bridge.preview(first, 101).unwrap();
    assert_eq!(live.endpoint(), "/scrobble/start");
    assert_eq!(live.body()["progress"], 0.0);
    bridge.stage(42, &live).unwrap();
    sample.at_ms += 5000;
    sample.position_ms = 5000;
    let entry = library.observe(&sample).unwrap().unwrap();
    assert!(entry.watched && entry.playing);
    let history = bridge
        .preview(
            library.latest_completion(entry.id).unwrap().unwrap().id,
            101,
        )
        .unwrap();
    assert_eq!(history.endpoint(), "/sync/history");
    let value = &history.body()["shows"][0];
    assert!(value.get("status").is_none());
    assert_eq!(value["seasons"].as_array().unwrap().len(), 1);
    assert_eq!(value["seasons"][0]["number"], 2);
    let [episode] = value["seasons"][0]["episodes"]
        .as_array()
        .unwrap()
        .as_slice()
    else {
        panic!()
    };
    assert_eq!(episode["number"], 3);
    assert_eq!(
        humantime::parse_rfc3339(episode["watched_at"].as_str().unwrap())
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
        sample.at_ms as u128
    );
    assert_eq!(bridge.deliver(42,&live,|request|{
        assert_eq!(request.body(),&json!({"show":{"ids":{"simkl":101}},"progress":50.0,"episode":{"season":2,"number":3}}));
        response(201,START,None)
    }).unwrap(), State::Acknowledged);
    bridge.stage(42, &history).unwrap();
    assert!(matches!(
        bridge.ready(42, &history),
        Err(Error::Cooldown(_))
    ));
    assert_eq!(
        history
            .classify(201, &serde_json::from_str(EPISODE).unwrap(), None)
            .0,
        State::Acknowledged
    );
    sample.state = Playback::Paused;
    sample.at_ms += 1;
    library.observe(&sample).unwrap();
    assert!(matches!(bridge.preview(first, 101), Err(Error::Stale)));
}

#[test]
fn no_post_on_stage_reopen_wrong_account_duplicate_or_wrong_match() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("lib.sqlite");
    let queue = dir.path().join("queue.sqlite");
    let library = Library::open(&db).unwrap();
    let id = watched(&library, "Fixture Private (2026)");
    let mut bridge = Bridge::open(&library, &queue).unwrap();
    let p = bridge.preview(id, 100).unwrap();
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::NotPending)
    ));
    assert_eq!(bridge.stage(42, &p).unwrap(), State::Pending);
    assert_eq!(bridge.stage(42, &p).unwrap(), State::Pending);
    assert_eq!(bridge.deliveries(42).unwrap().len(), 1);
    assert!(bridge.deliveries(7).unwrap().is_empty());
    assert!(matches!(
        bridge.deliver(7, &p, |_| panic!()),
        Err(Error::NotPending)
    ));
    let wrong = bridge.preview(id, 555).unwrap();
    assert!(matches!(bridge.stage(42, &wrong), Err(Error::Conflict)));
    assert!(matches!(
        bridge.deliver(42, &wrong, |_| panic!()),
        Err(Error::Conflict)
    ));
    drop(bridge);
    drop(library);
    let library = Library::open(&db).unwrap();
    let mut bridge = Bridge::open(&library, &queue).unwrap();
    assert_eq!(
        bridge
            .deliver(42, &p, |req| {
                assert_eq!(req.body()["movies"][0]["ids"]["simkl"], 100);
                response(201, MOVIE, None)
            })
            .unwrap(),
        State::Acknowledged
    );
    assert_eq!(bridge.stage(42, &p).unwrap(), State::Acknowledged);
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::NotPending)
    ));
    assert_eq!(bridge.deliveries(42).unwrap()[0].attempts, 1);
    let other = Library::memory().unwrap();
    let mut bridge = Bridge::open(&other, &queue).unwrap();
    assert!(bridge.deliveries(42).unwrap().is_empty());
    assert_eq!(watched(&other, "Fixture Private (2026)"), id);
    assert!(matches!(bridge.stage(42, &p), Err(Error::Conflict)));
    let bytes = std::fs::read(&queue).unwrap();
    let stored = String::from_utf8_lossy(&bytes);
    for forbidden in ["Fixture Private", "statuses", "watched_at", "Bearer"] {
        assert!(!stored.contains(forbidden));
    }
}

#[test]
fn interrupted_delivery_is_durable_unknown_even_if_another_process_opens_it() {
    let dir = tempdir().unwrap();
    let queue = dir.path().join("queue.sqlite");
    let library = Library::memory().unwrap();
    let id = watched(&library, "A (2026)");
    let id2 = watched(&library, "B (2026)");
    let mut bridge = Bridge::open(&library, &queue).unwrap();
    let p = bridge.preview(id, 100).unwrap();
    let other = bridge.preview(id2, 200).unwrap();
    bridge.stage(42, &p).unwrap();
    bridge.stage(42, &other).unwrap();
    struct Interrupted;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = bridge.deliver(42, &p, |_| {
            let mut rival = Bridge::open(&library, &queue).unwrap();
            assert_eq!(rival.deliveries(42).unwrap()[0].state, State::Unknown);
            assert!(matches!(
                rival.deliver(42, &p, |_| panic!("unexpected post")),
                Err(Error::NotPending)
            ));
            assert!(matches!(rival.ready(42, &other), Err(Error::Cooldown(_))));
            std::panic::panic_any(Interrupted)
        });
    }));
    assert!(result.unwrap_err().is::<Interrupted>());
    drop(bridge);
    let mut reopened = Bridge::open(&library, &queue).unwrap();
    assert_eq!(reopened.stage(42, &p).unwrap(), State::Unknown);
    assert!(matches!(
        reopened.deliver(42, &p, |_| panic!()),
        Err(Error::NotPending)
    ));
    assert_eq!(reopened.deliveries(42).unwrap()[0].attempts, 1);
}

#[test]
fn unknown_transport_and_incomplete_acknowledgements_do_not_retry() {
    let library = Library::memory().unwrap();
    let id = watched(&library, "A (2026)");
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let p = bridge.preview(id, 100).unwrap();
    let good: serde_json::Value = serde_json::from_str(MOVIE).unwrap();
    let mut partial = good.clone();
    partial["not_found"]["shows"] = json!([{}]);
    let mut wrong = good.clone();
    wrong["added"]["statuses"][0]["request"]["ids"]["simkl"] = json!(666);
    let mut zero = good.clone();
    zero["added"]["movies"] = json!(0);
    let mut missing = good.clone();
    missing["not_found"] = json!({});
    for bad in [partial, wrong, zero, missing, json!({}), json!(null)] {
        assert_eq!(p.classify(201, &bad, None).0, State::Unknown);
    }
    for code in [200, 202, 204, 302, 408, 500, 503] {
        assert_eq!(p.classify(code, &good, None).0, State::Unknown);
    }
    bridge.stage(42, &p).unwrap();
    assert_eq!(
        bridge.deliver(42, &p, |_| Err(Error::Network)).unwrap(),
        State::Unknown
    );
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::NotPending)
    ));
}

#[test]
fn rate_and_auth_states_are_account_bound() {
    let library = Library::memory().unwrap();
    let id = watched(&library, "A (2026)");
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let p = bridge.preview(id, 100).unwrap();
    let before = now().unwrap();
    for account in [1, 2, 3, 4, 5] {
        bridge.stage(account, &p).unwrap();
    }
    assert_eq!(
        bridge
            .deliver(1, &p, |_| response(
                429,
                r#"{"error":"user_limit_exceeded"}"#,
                Some(45000)
            ))
            .unwrap(),
        State::Deferred
    );
    assert!(matches!(bridge.ready(1,&p),Err(Error::Cooldown(at)) if at>=before+45_000_000));
    assert_eq!(
        bridge.deliver(2, &p, |_| response(401, "", None)).unwrap(),
        State::NeedsAuth
    );
    assert_eq!(
        bridge
            .deliver(3, &p, |_| response(400, r#"{"error":"RATE_LIMIT"}"#, None))
            .unwrap(),
        State::Deferred
    );
    assert_eq!(
        bridge.deliver(4, &p, |_| response(404, "", None)).unwrap(),
        State::Rejected
    );
    assert_eq!(
        bridge
            .deliver(5, &p, |_| response(
                429,
                r#"{"error":"rate_limit"}"#,
                Some(45000)
            ))
            .unwrap(),
        State::Deferred
    );
    assert!(bridge.deliveries(5).unwrap()[0].retry_at_ms < now().unwrap() + 2000);
    bridge.cancel(1, id).unwrap();
    assert_eq!(bridge.stage(1, &p).unwrap(), State::Cancelled);
    assert!(matches!(bridge.cancel(4, id), Err(Error::NotPending)));
}

#[test]
fn undo_rename_and_unresolved_numbers_block_outbound_history() {
    let library = Library::memory().unwrap();
    let id = watched(&library, "A (2026)");
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let p = bridge.preview(id, 100).unwrap();
    bridge.stage(42, &p).unwrap();
    library.rename(p.event().media_id, "B (2026)").unwrap();
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::Conflict)
    ));
    library.set_watched(p.event().media_id, false).unwrap();
    let undo = library
        .latest_completion(p.event().media_id)
        .unwrap()
        .unwrap();
    assert!(matches!(
        bridge.preview(undo.id, 100),
        Err(Error::LocalOnly)
    ));
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::Stale)
    ));
    library.set_watched(p.event().media_id, true).unwrap();
    assert!(matches!(bridge.preview(id, 100), Err(Error::Stale)));
    for name in ["Unknown", "Range S02E03-E04", "Ambiguous OVA 2"] {
        let id = watched(&library, name);
        assert!(matches!(bridge.preview(id, 100), Err(Error::Unresolved)));
    }
    let anime = watched(&library, "Fixture - 07");
    let p = bridge.preview(anime, 202).unwrap();
    assert_eq!(p.body()["shows"][0]["seasons"][0]["number"], 1);
    assert_eq!(
        p.body()["shows"][0]["seasons"][0]["episodes"][0]["number"],
        7
    );
}

#[test]
fn do_not_adopt_another_database() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("not-queue.sqlite");
    let library = Library::open(&path).unwrap();
    assert!(matches!(Bridge::open(&library, &path), Err(Error::Schema)));
    library.add("Still works").unwrap();
}

#[test]
fn pause_and_exclusion_after_staging_take_effect_before_delivery() {
    let library = Library::memory().unwrap();
    let id = watched(&library, "A (2026)");
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let p = bridge.preview(id, 100).unwrap();
    bridge.stage(42, &p).unwrap();
    library.set_paused(true).unwrap();
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::Private)
    ));
    library.set_paused(false).unwrap();
    library
        .add_alias(p.event().media_id, "Other Name (2026)")
        .unwrap();
    library
        .set_title_ignored("Other Name (2026)", true)
        .unwrap();
    assert!(matches!(
        bridge.deliver(42, &p, |_| panic!()),
        Err(Error::Private)
    ));
    assert_eq!(bridge.deliveries(42).unwrap()[0].attempts, 0);
}

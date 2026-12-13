//! Real loopback OAuth callback and HTTPS transport. No live SIMKL account.
use super::*;
use crate::import::{Catalog, ImportError, Key, Watchlist};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../fixtures/watchlist-review.json")).unwrap()
}

fn ok(body: &Value) -> String {
    response_text("200 OK", &body.to_string())
}

fn login(account: i64, write: bool, reads: Vec<String>) -> (Session, Server) {
    let scope = if write {
        "media:read media:write"
    } else {
        "media:read"
    };
    let mut replies = vec![
        ok(
            &json!({"token_type":"Bearer","scope":scope,"access_token":"local-test","expires_in":3600}),
        ),
        // The browser profile label is not evidence of the API account.
        ok(&json!({"user":{"id":42},"account":{"id":account}})),
    ];
    replies.extend(reads);
    replies.push(response_text("200 OK", ""));
    let server = start(replies, "127.0.0.1");
    let mut auth = Authorization::begin("local-public-id", write).unwrap();
    auth.api.for_test_only(server.address, Some(&server.der));
    let mut callback = TcpStream::connect(&auth.address).unwrap();
    write!(callback, "GET /auth/simkl?code=fixture&state={}&iss=https%3A%2F%2Fsimkl.com HTTP/1.1\r\nHost: {}\r\n\r\n", auth.state.as_str(), auth.address).unwrap();
    (auth.finish().unwrap(), server)
}

fn close(session: Session, server: Server) -> Vec<String> {
    session.disconnect().unwrap();
    let wire = server.requests.join().unwrap();
    assert!(wire[0].starts_with("POST /oauth2/token "));
    assert!(wire[1].starts_with("GET /users/settings?"));
    assert!(wire.last().unwrap().starts_with("POST /oauth2/revoke "));
    wire[2..wire.len() - 1]
        .iter()
        .map(|req| {
            let (head, body) = req.split_once("\r\n\r\n").unwrap();
            assert!(body.is_empty());
            assert!(
                head.to_ascii_lowercase()
                    .contains("authorization: bearer local-test")
            );
            assert!(!head.to_ascii_lowercase().contains("cookie:"));
            let first = head.lines().next().unwrap();
            assert!(first.starts_with("GET /sync/"));
            assert!(!first.contains("local-test"));
            let (prefix, rest) = first
                .split_once("client_id=local-public-id&app-name=mirusync&app-version=")
                .unwrap();
            assert_eq!(rest, concat!(env!("CARGO_PKG_VERSION"), " HTTP/1.1"));
            prefix
                .trim_start_matches("GET ")
                .trim_end_matches(['?', '&'])
                .to_owned()
        })
        .collect()
}

fn baseline() -> Vec<String> {
    let data = fixture();
    let first = &data["batches"][0];
    let mut responses = vec![ok(&first["activities"])];
    responses.extend(
        first["responses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| ok(&r["body"])),
    );
    responses
}

const ACTIVITIES: &str = "/sync/activities";
const DELTA: &str = "/sync/all-items?date_from=2026-05-07T14%3A10%3A00.125Z";
const AUDIT: &str = "/sync/all-items/movies?extended=simkl_ids_only";
const SHOW: Key = Key {
    catalog: Catalog::Shows,
    simkl_id: 101,
};

#[test]
fn authenticated_preview_preserves_local_state_and_only_reads_changed_buckets() {
    let library = Library::memory().unwrap();
    let movie = library.add("Private local media (2026)").unwrap();
    library.set_watched(movie.id, true).unwrap();
    let before = library.events(0).unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    assert!(list.view().is_none());
    let data = fixture();
    let second = &data["batches"][1];
    let mut reads = baseline();
    reads.extend([
        ok(&data["batches"][0]["activities"]), // no list pull
        ok(&second["activities"]),
        ok(&second["responses"][0]["body"]),
        ok(&second["responses"][1]["body"]),
    ]);
    let (mut session, server) = login(42, false, reads);
    assert!(!session.can_write());
    let first = list.refresh(&mut session).unwrap();
    assert_eq!(first.items().len(), 2);
    assert_eq!(first.items()[&SHOW].status, "completed");
    list.refresh(&mut session).unwrap();
    let updated = list.refresh(&mut session).unwrap();
    assert_eq!(updated.items()[&SHOW].status, "watching");
    assert!(updated.possible_removals().contains(&Key {
        catalog: Catalog::Movies,
        simkl_id: 101
    }));
    assert!(updated.missing_details().contains(&Key {
        catalog: Catalog::Movies,
        simkl_id: 102
    }));
    assert_eq!(library.events(0).unwrap(), before);
    assert_eq!(
        close(session, server),
        [
            ACTIVITIES,
            "/sync/all-items/shows",
            "/sync/all-items/movies",
            "/sync/all-items/anime",
            ACTIVITIES,
            ACTIVITIES,
            DELTA,
            AUDIT,
        ]
    );
}

#[test]
fn wrong_api_account_write_capable_or_expired_grant_never_reads_lists() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    for (account, write, expired) in [(7, false, false), (42, true, false), (42, false, true)] {
        let (mut session, server) = login(account, write, vec![]);
        if expired {
            session.access.expires = Instant::now();
        }
        assert!(matches!(list.refresh(&mut session), Err(Error::Account)));
        assert!(list.view().is_none());
        assert!(close(session, server).is_empty());
    }
}

#[test]
fn lost_authorization_preserves_cursor_and_only_same_account_can_resume() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let data = fixture();
    let second = &data["batches"][1];
    let updates = [
        ok(&second["activities"]),
        ok(&second["responses"][0]["body"]),
    ];
    let mut reads = baseline();
    reads.extend(updates.clone());
    reads.push(response_text(
        "401 Unauthorized",
        r#"{"error":"invalid_token"}"#,
    ));
    let (mut session, server) = login(42, false, reads);
    list.refresh(&mut session).unwrap();
    for _ in 0..2 {
        assert!(matches!(list.refresh(&mut session), Err(Error::Account)));
        let view = list.view().unwrap();
        assert_eq!(view.items()[&SHOW].status, "completed");
        assert_eq!(view.cursor(), Some("2026-05-07T14:10:00.125Z"));
    }
    assert_eq!(&close(session, server)[4..], [ACTIVITIES, DELTA, AUDIT]);

    let (mut wrong, server) = login(7, false, vec![]);
    assert!(matches!(list.refresh(&mut wrong), Err(Error::Account)));
    assert!(close(wrong, server).is_empty());

    let mut retry = Vec::from(updates);
    retry.push(ok(&second["responses"][1]["body"]));
    let (mut same, server) = login(42, false, retry);
    assert_eq!(
        list.refresh(&mut same).unwrap().items()[&SHOW].status,
        "watching"
    );
    assert_eq!(close(same, server), [ACTIVITIES, DELTA, AUDIT]);
}

#[test]
fn oversize_movies_are_split_by_supported_status_without_dropping_a_bucket() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let mut reads = baseline();
    reads.splice(
        2..2,
        [
            response_text("400 Bad Request", r#"{"error":"max_items"}"#),
            ok(&json!({})),
        ],
    );
    reads.insert(
        5,
        ok(&json!({"movies":[{"movie":{"title":"Other","ids":{"simkl":11}},"status":"dropped"}]})),
    );
    let (mut session, server) = login(42, false, reads);
    assert_eq!(list.refresh(&mut session).unwrap().items().len(), 3);
    assert_eq!(
        close(session, server),
        [
            ACTIVITIES,
            "/sync/all-items/shows",
            "/sync/all-items/movies",
            "/sync/all-items/movies/plantowatch",
            "/sync/all-items/movies/completed",
            "/sync/all-items/movies/dropped",
            "/sync/all-items/anime",
        ]
    );
}

#[test]
fn failed_split_never_exposes_an_incomplete_baseline() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let mut reads = baseline();
    reads.truncate(2);
    let too_many = response_text("400 Bad Request", r#"{"error":"max_items"}"#);
    reads.extend([too_many.clone(), too_many]);
    let (mut session, server) = login(42, false, reads);
    assert!(matches!(
        list.refresh(&mut session),
        Err(Error::Watchlist(ImportError::SplitRequired))
    ));
    assert!(list.view().is_none());
    assert_eq!(close(session, server).len(), 4);
}

#[test]
fn daily_limit_does_not_retry_or_mistake_an_error_for_an_empty_list() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let mut reads = baseline();
    reads[3] = response_text(
        "429 Too Many Requests\r\nRetry-After: 45000",
        r#"{"error":"user_limit_exceeded"}"#,
    );
    let (mut session, server) = login(42, false, reads);
    let before = crate::now().unwrap();
    let Err(Error::Cooldown(until)) = list.refresh(&mut session) else {
        panic!("expected cooldown")
    };
    assert!(until >= before + 45_000_000);
    assert!(matches!(list.refresh(&mut session),Err(Error::Cooldown(next)) if next==until));
    assert!(list.view().is_none());
    assert_eq!(close(session, server).len(), 4);
}

#[test]
fn empty_new_account_is_distinct_from_a_failed_read_and_does_not_poll_lists() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let mut fresh = fixture()["batches"][0]["activities"].take();
    fresh["all"] = Value::Null;
    for domain in ["movies", "tv_shows", "anime"] {
        for value in fresh[domain].as_object_mut().unwrap().values_mut() {
            *value = Value::Null;
        }
    }
    let reads = vec![
        ok(&fresh),
        ok(&json!({})),
        ok(&json!({})),
        ok(&json!({})),
        ok(&fresh),
        response_text("503 Service Unavailable", "{}"),
    ];
    let (mut session, server) = login(42, false, reads);
    assert!(list.view().is_none());
    assert!(list.refresh(&mut session).unwrap().items().is_empty());
    assert!(list.refresh(&mut session).unwrap().cursor().is_none());
    assert!(matches!(list.refresh(&mut session), Err(Error::Network)));
    assert!(list.view().unwrap().items().is_empty());
    assert_eq!(
        close(session, server),
        [
            ACTIVITIES,
            "/sync/all-items/shows",
            "/sync/all-items/movies",
            "/sync/all-items/anime",
            ACTIVITIES,
            ACTIVITIES,
        ]
    );
}

#[test]
fn oversized_delta_keeps_the_exact_watermark_on_each_narrower_request() {
    let library = Library::memory().unwrap();
    let mut list = Watchlist::new(&library, 42).unwrap();
    let data = fixture();
    let second = &data["batches"][1];
    let mut reads = baseline();
    reads.extend([
        ok(&second["activities"]),
        response_text("400 Bad Request", r#"{"error":"max_items"}"#),
        ok(&second["responses"][0]["body"]),
        ok(&json!({})),
        ok(&json!({})),
        ok(&second["responses"][1]["body"]),
    ]);
    let (mut session, server) = login(42, false, reads);
    list.refresh(&mut session).unwrap();
    assert_eq!(
        list.refresh(&mut session).unwrap().items()[&SHOW].status,
        "watching"
    );
    assert_eq!(
        &close(session, server)[4..],
        [
            ACTIVITIES,
            DELTA,
            "/sync/all-items/shows?date_from=2026-05-07T14%3A10%3A00.125Z",
            "/sync/all-items/movies?date_from=2026-05-07T14%3A10%3A00.125Z",
            "/sync/all-items/anime?date_from=2026-05-07T14%3A10%3A00.125Z",
            AUDIT,
        ]
    );
}

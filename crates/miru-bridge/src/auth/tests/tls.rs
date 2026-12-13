//! Entirely loopback: no credentials, external network or system root installation.
use super::*;
use crate::State;
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use std::{net::SocketAddr, sync::Arc, thread::JoinHandle};

struct Server {
    address: SocketAddr,
    der: Vec<u8>,
    requests: JoinHandle<Vec<String>>,
}

fn start(replies: Vec<String>, name: &str) -> Server {
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    socket.set_nonblocking(true).unwrap();
    let address = socket.local_addr().unwrap();
    let key = rcgen::generate_simple_self_signed(vec![name.into()]).unwrap();
    let der = key.cert.der().to_vec();
    let config =
        ServerConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![key.cert.der().clone()],
                PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()).into(),
            )
            .unwrap();
    let cfg = Arc::new(config);
    let requests = std::thread::spawn(move || {
        let mut result = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        for response in replies {
            let peer = loop {
                assert!(Instant::now() < deadline, "missing request");
                if let Ok((peer, _)) = socket.accept() {
                    break peer;
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            peer.set_nonblocking(false).unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            peer.set_write_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut stream = StreamOwned::new(ServerConnection::new(cfg.clone()).unwrap(), peer);
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            while buf.len() < 16384 {
                let Ok(n) = stream.read(&mut chunk) else {
                    break;
                };
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(end) = buf.windows(4).position(|b| b == b"\r\n\r\n") {
                    let length = std::str::from_utf8(&buf[..end])
                        .unwrap()
                        .lines()
                        .find_map(|line| {
                            line.to_lowercase()
                                .strip_prefix("content-length: ")?
                                .parse::<usize>()
                                .ok()
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            if !buf.is_empty() {
                result.push(String::from_utf8(buf).unwrap());
                stream.write_all(response.as_bytes()).unwrap();
                stream.flush().unwrap();
            }
        }
        result
    });
    Server {
        address,
        der,
        requests,
    }
}

fn response_text(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

#[test]
fn no_client_data_before_certificate_and_hostname_validation() {
    for (name, trust) in [("127.0.0.1", false), ("wrong-name.test", true)] {
        let server = start(vec![String::new()], name);
        let mut api = Api::new("fixture-only").unwrap();
        api.for_test_only(server.address, trust.then_some(server.der.as_slice()));
        assert!(matches!(
            api.get("/users/settings", "dummy"),
            Err(Error::Network)
        ));
        assert!(server.requests.join().unwrap().is_empty());
    }
}

#[test]
fn redirect_never_forwards_an_authenticated_request() {
    let response = response_text("307 Temporary Redirect\r\nLocation: /forbidden", "");
    let server = start(vec![response], "127.0.0.1");
    let mut api = Api::new("fixture-only").unwrap();
    api.for_test_only(server.address, Some(&server.der));
    assert_eq!(
        api.post("/sync/history", "dummy", &json!({}))
            .unwrap()
            .status,
        307
    );
    assert_eq!(server.requests.join().unwrap().len(), 1);
}

#[test]
fn ephemeral_tls_callback_to_exact_event_ack_and_revoke() {
    let server = start(
        vec![
            response_text(
                "200 OK",
                r#"{"token_type":"Bearer","scope":"media:read media:write","access_token":"fixture-only","expires_in":3600}"#,
            ),
            response_text("200 OK", r#"{"account":{"id":42}}"#),
            response_text(
                "201 Created",
                include_str!("../../../tests/fixtures/episode-201.json"),
            ),
            response_text("200 OK", ""),
        ],
        "127.0.0.1",
    );
    let mut a = Authorization::begin("local-public-id", true).unwrap();
    a.api.for_test_only(server.address, Some(&server.der));
    let redirect = a.redirect();
    let challenge_expected = challenge(&a.verifier);
    let mut callback = TcpStream::connect(&a.address).unwrap();
    write!(callback,"GET /auth/simkl?code=fixture-code&state={}&iss=https%3A%2F%2Fsimkl.com HTTP/1.1\r\nHost: {}\r\n\r\n",a.state.as_str(),a.address).unwrap();
    let session = a.finish().unwrap();
    let library = Library::memory().unwrap();
    let item = library.add("Confidential Local Title S02E03").unwrap();
    library.set_watched(item.id, true).unwrap();
    let event = library.latest_completion(item.id).unwrap().unwrap();
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let proposal = bridge.preview(event.id, 101).unwrap();
    assert_eq!(bridge.stage(42, &proposal).unwrap(), State::Pending);
    assert_eq!(
        bridge.send(&session, 42, &proposal).unwrap(),
        State::Acknowledged
    );
    session.disconnect().unwrap();
    let wire = server.requests.join().unwrap();
    let [exchange, settings, history, revoke] = wire.as_slice() else {
        panic!("wrong request count")
    };
    for req in &wire {
        assert!(req.to_lowercase().contains(&format!(
            "user-agent: mirusync/{}",
            env!("CARGO_PKG_VERSION")
        )));
        assert!(!req.contains("Confidential Local Title"));
        assert!(!req.lines().next().unwrap().contains("fixture-only"));
        assert!(!req.contains("client_secret"));
    }
    assert!(exchange.starts_with("POST /oauth2/token HTTP/1.1"));
    let params = form_urlencoded::parse(exchange.split_once("\r\n\r\n").unwrap().1.as_bytes())
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(params["redirect_uri"], redirect);
    assert_eq!(params["code"], "fixture-code");
    assert_eq!(challenge(&params["code_verifier"]), challenge_expected);
    assert!(settings.starts_with(
        "GET /users/settings?client_id=local-public-id&app-name=mirusync&app-version="
    ));
    assert!(history.starts_with(
        "POST /sync/history?client_id=local-public-id&app-name=mirusync&app-version="
    ));
    assert!(
        history
            .to_lowercase()
            .contains("authorization: bearer fixture-only")
    );
    assert_eq!(
        &serde_json::from_str::<serde_json::Value>(history.split_once("\r\n\r\n").unwrap().1)
            .unwrap(),
        proposal.body()
    );
    assert!(revoke.starts_with("POST /oauth2/revoke HTTP/1.1"));
    assert!(revoke.ends_with("token=fixture-only"));
}

mod watchlist;

#[test]
fn anime_catalog_requests_only_the_public_numeric_id_and_no_account() {
    let server = start(
        vec![
            response_text(
                "200 OK",
                r#"{"title":"Synthetic Anime","anime_type":"tv","ids":{"simkl":931899}}"#,
            ),
            response_text(
                "200 OK",
                r#"[{"title":"Synthetic episode","episode":1,"type":"episode","aired":true,"ids":{"simkl_id":994},"tvdb":{"season":3,"episode":13}}]"#,
            ),
        ],
        "127.0.0.1",
    );
    let mut api = Api::new("catalog-fixture").unwrap();
    api.for_test_only(server.address, Some(&server.der));
    let result = crate::catalog::review_with(&api, 931899, 1).unwrap();
    assert_eq!((result.simkl_title_id, result.number), (931899, 1));
    let req = server.requests.join().unwrap();
    assert_eq!(req.len(), 2);
    assert!(req[0].starts_with("GET /anime/931899?client_id=catalog-fixture&"));
    assert!(req[1].starts_with("GET /anime/episodes/931899?client_id=catalog-fixture&"));
    assert!(
        !req.iter()
            .any(|r| r.to_ascii_lowercase().contains("authorization:"))
    );
}

#[test]
fn anime_history_sends_native_number_not_tv_season_and_reads_exact_episode_only() {
    let server = start(
        vec![
            response_text(
                "200 OK",
                r#"{"token_type":"Bearer","scope":"media:read media:write","access_token":"fixture-only","expires_in":3600}"#,
            ),
            response_text("200 OK", r#"{"account":{"id":42}}"#),
            response_text(
                "201 Created",
                r#"{"added":{"movies":0,"shows":0,"episodes":1,"statuses":[{"request":{"ids":{"simkl":931899}},"response":{"simkl_type":"anime","status":"watching"}}]},"not_found":{"movies":[],"shows":[],"episodes":[]}}"#,
            ),
            response_text("200 OK", ""),
        ],
        "127.0.0.1",
    );
    let mut a = Authorization::begin("local-public-id", true).unwrap();
    a.api.for_test_only(server.address, Some(&server.der));
    let mut callback = TcpStream::connect(&a.address).unwrap();
    write!(callback, "GET /auth/simkl?code=fixture-code&state={}&iss=https%3A%2F%2Fsimkl.com HTTP/1.1\r\nHost: {}\r\n\r\n", a.state.as_str(), a.address).unwrap();
    let session = a.finish().unwrap();
    let library = Library::memory().unwrap();
    let item = library.add("Synthetic Local Anime - 01").unwrap();
    library.set_watched(item.id, true).unwrap();
    let event = library.latest_completion(item.id).unwrap().unwrap();
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let proposal = bridge.preview(event.id, 931899).unwrap();
    bridge.stage(42, &proposal).unwrap();
    assert_eq!(
        bridge.send(&session, 42, &proposal).unwrap(),
        State::Acknowledged
    );
    session.disconnect().unwrap();
    let req = server.requests.join().unwrap();
    assert!(req[2].starts_with("POST /sync/history?"));
    assert!(req[2].contains("\"anime\":[{"));
    assert!(req[2].contains("\"episodes\":[{\"number\":1,"));
    assert!(!req[2].contains("\"season\""));
    assert!(!req[2].contains("Synthetic Local Anime"));
    let wrong_episode = json!([{
        "ids":{"simkl":931899},"simkl":931899,"result":true,"season":1,"episode":13,
        "seasons":[{"number":1,"episodes":[{"number":13,"watched":true}]}]
    }]);
    assert_eq!(
        proposal.readback(&wrong_episode),
        crate::Readback::Inconclusive
    );
}

#[test]
fn reopened_unknown_after_undo_only_looks_up_the_original_episode() {
    let server = start(
        vec![
            response_text("500 Internal Server Error", "{}"),
            response_text(
                "200 OK",
                r#"[{"ids":{"simkl":931899},"simkl":931899,"result":true,
            "season":1,"episode":7,"seasons":[{"number":1,"episodes":[
                {"number":6,"watched":false},{"number":7,"watched":true}]}]}]"#,
            ),
        ],
        "127.0.0.1",
    );
    let mut api = Api::new("local-public-id").unwrap();
    api.for_test_only(server.address, Some(&server.der));
    let mut session = Session {
        api,
        account: 42,
        access: Access::parse(grant("media:read media:write")).unwrap(),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("library.sqlite");
    let queue = dir.path().join("queue.sqlite");
    let (media, event, before) = {
        let lib = Library::open(&path).unwrap();
        let item = lib.add("Private fixture - 07").unwrap();
        lib.set_watched(item.id, true).unwrap();
        let event = lib.latest_completion(item.id).unwrap().unwrap().id;
        let mut bridge = Bridge::open(&lib, &queue).unwrap();
        let p = bridge.preview(event, 931899).unwrap();
        bridge.stage(42, &p).unwrap();
        assert_eq!(bridge.send(&session, 42, &p).unwrap(), State::Unknown);
        lib.set_watched(item.id, false).unwrap();
        (item.id, event, bridge.deliveries(42).unwrap())
    };
    // Elapse only the synthetic cooldown. Neither a retry nor a second history write.
    rusqlite::Connection::open(&queue)
        .unwrap()
        .execute("UPDATE throttle SET until_ms=0", [])
        .unwrap();
    let lib = Library::open(&path).unwrap();
    let mut bridge = Bridge::open(&lib, &queue).unwrap();
    let target = bridge.verification_target(42, event, 931899).unwrap();
    assert!(matches!(
        bridge.send(&session, 42, &target),
        Err(Error::Stale)
    ));
    assert!(matches!(
        bridge.verify(&session, 99, &target),
        Err(Error::Account)
    ));
    session.access = Access::parse(grant("media:read")).unwrap();
    assert!(matches!(
        bridge.verify(&session, 42, &target),
        Err(Error::Account)
    ));
    session.access = Access::parse(grant("media:read media:write")).unwrap();
    assert_eq!(
        bridge.verify(&session, 42, &target).unwrap(),
        crate::Readback::Watched
    );
    assert!(!lib.get(media).unwrap().watched);
    assert_eq!(bridge.deliveries(42).unwrap(), before);
    let wire = server.requests.join().unwrap();
    let [write, lookup] = wire.as_slice() else {
        panic!("expected one original write and one readback")
    };
    assert!(write.starts_with("POST /sync/history?"));
    assert!(lookup.starts_with("POST /sync/watched?extended=episodes,specials&"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(lookup.split_once("\r\n\r\n").unwrap().1)
            .unwrap(),
        json!([{"ids":{"simkl":931899},"season":1,"episode":7}])
    );
    assert!(
        wire.iter()
            .all(|request| !request.contains("Private fixture"))
    );
}

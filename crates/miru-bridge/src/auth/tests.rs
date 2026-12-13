use super::*;
use crate::Bridge;
use miru_core::Library;
use serde_json::json;

fn response(payload: serde_json::Value) -> Response {
    Response {
        status: 200,
        retry_after: None,
        bytes: Zeroizing::new(payload.to_string().into_bytes()),
    }
}
fn grant(scope: &str) -> Response {
    response(
        json!({"access_token":"test-only","token_type":"bEaReR","scope":scope,
        "expires_in":3600,"refresh_token":"discard-this"}),
    )
}

#[test]
fn pkce_s256_rfc7636_and_distinct_authorizations() {
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let a = Authorization::begin("public-fixture", true).unwrap();
    let b = Authorization::begin("public-fixture", false).unwrap();
    assert_ne!(*a.state, *b.state);
    assert_ne!(*a.verifier, *b.verifier);
    assert_eq!(a.verifier.len(), 43);
    assert!(
        a.consent_url()
            .starts_with("https://simkl.com/oauth2/authorize?")
    );
    assert!(a.consent_url().contains("code_challenge_method=S256"));
    assert!(a.consent_url().contains("scope=media%3Aread+media%3Awrite"));
    assert!(!b.consent_url().contains("write"));
    assert!(!a.consent_url().contains(a.verifier.as_str()));
    assert!(!a.local_url().contains(a.state.as_str()));
    assert_eq!(
        a.api.url("/users/settings"),
        format!(
            "https://api.simkl.com/users/settings?client_id=public-fixture&app-name=mirusync&app-version={}",
            env!("CARGO_PKG_VERSION")
        )
    );
    for client in [
        "",
        "simkl_at_fixture",
        "simkl_rt_fixture",
        "bad\r\nheader",
        "id&redirect=bogus",
    ] {
        assert!(matches!(
            Authorization::begin(client, true),
            Err(Error::ClientId)
        ));
    }
}

#[test]
fn callbacks_require_exact_issuer_state_path_and_unambiguous_grant() {
    let a = Authorization::begin("public-fixture", true).unwrap();
    let valid = format!(
        "/auth/simkl?code=fixture&state={}&iss=https%3A%2F%2Fsimkl.com",
        a.state.as_str()
    );
    assert_eq!(a.callback(&valid).unwrap().as_str(), "fixture");
    for bad in [
        valid.replace("simkl.com", "example.net"),
        valid.replace("auth/simkl", "auth/other"),
        valid.replace("code=fixture", "error=access_denied"),
        valid.replace("code=fixture", "code="),
        valid.replace(a.state.as_str(), "other"),
        format!("{valid}&code=second"),
        format!("{valid}&error=access_denied"),
        format!("{valid}#fragment"),
    ] {
        assert!(matches!(a.callback(&bad), Err(Error::Auth)));
    }
}

#[test]
fn actual_loopback_handoff_and_no_remote_requests() {
    let mut a = Authorization::begin("public-fixture", true).unwrap();
    a.created = Instant::now() - (TIMEOUT - Duration::from_secs(6));
    let addr = a.address.clone();
    let target = format!(
        "/auth/simkl?code=test-code&iss=https%3A%2F%2Fsimkl.com&state={}",
        a.state.as_str()
    );
    let serve = std::thread::spawn(move || a.wait());
    let get = |target: &str, host: &str| {
        let mut client = TcpStream::connect(&addr).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        write!(client, "GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut answer = String::new();
        client.read_to_string(&mut answer).unwrap();
        answer
    };
    assert!(get(&target, "wrong-host.test").is_empty());
    let redirect = get("/begin", &addr);
    assert!(
        redirect.starts_with("HTTP/1.1 302 Found\r\nLocation: https://simkl.com/oauth2/authorize?")
    );
    assert!(redirect.contains("Cache-Control: no-store"));
    let final_page = get(&target, &addr);
    assert!(!final_page.contains("test-code"));
    assert_eq!(serve.join().unwrap().unwrap().as_str(), "test-code");
}

#[test]
fn account_verified_from_settings_not_profile_and_scope_is_exact() {
    let id = account_id(response(json!({"user":{"id":7},"account":{"id":42}}))).unwrap();
    assert_eq!(id, 42);
    assert!(account_id(response(json!({"user":{"id":7}}))).is_err());
    assert!(Access::parse(response(json!([]))).is_err());
    assert!(Access::parse(response(json!(null))).is_err());
    assert!(Access::parse(grant("media:write")).is_err());
    for scope in [
        "media:read",
        "media:read media:write-all",
        "media:read MEDIA:WRITE",
    ] {
        assert!(!Access::parse(grant(scope)).unwrap().write);
    }
    assert!(
        Access::parse(grant("media:read media:write"))
            .unwrap()
            .write
    );
}

#[test]
fn wrong_account_read_only_or_expired_session_cannot_post() {
    let library = Library::memory().unwrap();
    let item = library.add("Fixture (2026)").unwrap();
    library.set_watched(item.id, true).unwrap();
    let event = library.latest_completion(item.id).unwrap().unwrap();
    let mut bridge = Bridge::open(&library, ":memory:").unwrap();
    let p = bridge.preview(event.id, 100).unwrap();
    bridge.stage(42, &p).unwrap();
    let mut session = Session {
        api: Api::new("public-fixture").unwrap(),
        account: 42,
        access: Access::parse(grant("media:read")).unwrap(),
    };
    assert!(matches!(bridge.send(&session, 42, &p), Err(Error::Account)));
    assert!(matches!(
        bridge.send_anime(&session, 42, &p),
        Err(Error::Account)
    ));
    session.access = Access::parse(grant("media:read media:write")).unwrap();
    session.account = 5;
    assert!(matches!(bridge.send(&session, 42, &p), Err(Error::Account)));
    assert!(matches!(
        bridge.send_anime(&session, 42, &p),
        Err(Error::Account)
    ));
    session.account = 42;
    session.access.expires = Instant::now();
    assert!(matches!(bridge.send(&session, 42, &p), Err(Error::Account)));
    assert!(matches!(
        bridge.send_anime(&session, 42, &p),
        Err(Error::Account)
    ));
    assert_eq!(bridge.deliveries(42).unwrap()[0].attempts, 0);
}

mod tls;

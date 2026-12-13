//! One-session public-client flow, not an embedded webview or a token file.
//! https://api.simkl.org/api-reference/oauth2-authorization-code
use crate::{
    Error, Proposal, Result,
    http::{Api, Response},
};
use base64::prelude::*;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const PATH: &str = "/auth/simkl";
const ISSUER: &str = "https://simkl.com";
const TIMEOUT: Duration = Duration::from_secs(300);

pub struct Authorization {
    api: Api,
    listener: TcpListener,
    address: String,
    state: Zeroizing<String>,
    verifier: Zeroizing<String>,
    write: bool,
    created: Instant,
}

fn random() -> Result<Zeroizing<String>> {
    let mut bytes = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *bytes).map_err(|_| Error::Auth)?;
    Ok(Zeroizing::new(BASE64_URL_SAFE_NO_PAD.encode(*bytes)))
}

fn challenge(verifier: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

impl Authorization {
    /// Register http://127.0.0.1/auth/simkl for a V2 desktop client. SIMKL
    /// permits a dynamic loopback port; reuse that exact port at exchange.
    /// This binds locally. No SIMKL requests are made here.
    pub fn begin(client_id: &str, write: bool) -> Result<Self> {
        let api = Api::new(client_id)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|_| Error::Loopback)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| Error::Loopback)?;
        let address = listener
            .local_addr()
            .map_err(|_| Error::Loopback)?
            .to_string();
        Ok(Self {
            api,
            listener,
            address,
            write,
            created: Instant::now(),
            state: random()?,
            verifier: random()?,
        })
    }

    /// Safe to display temporarily in the local terminal. No state, verifier,
    /// bearer, or authorization code in the displayed URL.
    pub fn local_url(&self) -> String {
        format!("http://{}/begin", self.address)
    }

    fn redirect(&self) -> String {
        format!("http://{}{PATH}", self.address)
    }

    fn consent_url(&self) -> String {
        let scope = if self.write {
            "media:read media:write"
        } else {
            "media:read"
        };
        let query = form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("client_id", self.api.client_id.as_str()),
                ("response_type", "code"),
                ("scope", scope),
                ("redirect_uri", &self.redirect()),
                ("state", &self.state),
                ("code_challenge", &challenge(&self.verifier)),
                ("code_challenge_method", "S256"),
            ])
            .finish();
        format!("{ISSUER}/oauth2/authorize?{query}")
    }

    fn callback(&self, target: &str) -> Result<Zeroizing<String>> {
        let (path, query) = target.split_once('?').ok_or(Error::Auth)?;
        if path != PATH || query.contains('#') {
            return Err(Error::Auth);
        }
        let mut values = std::collections::HashMap::new();
        for (k, v) in form_urlencoded::parse(query.as_bytes()) {
            if values.insert(k, v).is_some() {
                return Err(Error::Auth);
            }
        }
        if values.get("state").map(|v| v.as_ref()) != Some(self.state.as_str())
            || values.get("iss").map(|v| v.as_ref()) != Some(ISSUER)
            || values.contains_key("error")
        {
            return Err(Error::Auth);
        }
        values
            .remove("code")
            .filter(|s| !s.is_empty() && s.is_ascii() && !s.chars().any(char::is_control))
            .map(|code| Zeroizing::new(code.into_owned()))
            .ok_or(Error::Auth)
    }

    fn wait(&self) -> Result<Zeroizing<String>> {
        while self.created.elapsed() < TIMEOUT {
            let (mut stream, _) = match self.listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                Err(_) => return Err(Error::Loopback),
            };
            let Some(target) = read_target(&mut stream, &self.address) else {
                continue;
            };
            if target.as_str() == "/begin" {
                reply(
                    &mut stream,
                    "302 Found",
                    &format!("Location: {}\r\n", self.consent_url()),
                    "",
                );
            } else if target.starts_with("/auth/simkl?") {
                let code = self.callback(&target);
                reply(
                    &mut stream,
                    "200 OK",
                    "",
                    "Return to MiruSync to check sign-in. You may close this tab.",
                );
                return code;
            } else {
                reply(&mut stream, "404 Not Found", "", "Not a sign-in request.");
            }
        }
        Err(Error::Auth)
    }

    /// Consumes a single callback. The loopback listener is dropped even on errors.
    pub fn finish(self) -> Result<Session> {
        let code = self.wait()?;
        let redirect = self.redirect();
        drop(self.listener);
        let token = self.api.form(
            "/oauth2/token",
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &redirect),
                ("code_verifier", &self.verifier),
            ],
        )?;
        let access = Access::parse(token)?;
        let account = if access.write == self.write {
            self.api
                .get("/users/settings", &access.token)
                .and_then(account_id)
        } else {
            Err(Error::Account)
        };
        match account {
            Ok(account) => Ok(Session {
                api: self.api,
                account,
                access,
            }),
            Err(err) => {
                let _ = self.api.form("/oauth2/revoke", &[("token", &access.token)]);
                Err(err)
            }
        }
    }
}

fn read_target(stream: &mut TcpStream, address: &str) -> Option<Zeroizing<String>> {
    let start = Instant::now();
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .ok()?;
    let mut bytes = Zeroizing::new([0u8; 8192]);
    let mut n = 0;
    while start.elapsed() < Duration::from_secs(2) {
        let k = stream.read(&mut bytes[n..]).ok()?;
        if k == 0 {
            return None;
        }
        n += k;
        if let Some(end) = bytes[..n].windows(4).position(|s| s == b"\r\n\r\n") {
            let mut lines = std::str::from_utf8(&bytes[..end]).ok()?.split("\r\n");
            let target = lines
                .next()?
                .strip_prefix("GET ")?
                .strip_suffix(" HTTP/1.1")?;
            let mut hosts = lines.filter_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case("host").then_some(value.trim())
            });
            if hosts.next()? != address || hosts.next().is_some() || target.contains(' ') {
                return None;
            }
            return Some(Zeroizing::new(target.to_owned()));
        }
    }
    None
}

fn reply(stream: &mut TcpStream, status: &str, headers: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
}

struct Access {
    token: Zeroizing<String>,
    write: bool,
    expires: Instant,
    last_get: Instant,
}

impl Access {
    fn parse(response: Response) -> Result<Self> {
        if response.status != 200 {
            return Err(Error::Auth);
        }
        let mut obj = response.json();
        if !obj.is_object() {
            return Err(Error::Auth);
        }
        if let serde_json::Value::String(refresh) = obj["refresh_token"].take() {
            drop(Zeroizing::new(refresh));
        }
        let serde_json::Value::String(token) = obj["access_token"].take() else {
            return Err(Error::Auth);
        };
        let token = Zeroizing::new(token);
        if token.is_empty()
            || !token.bytes().all(|v| v.is_ascii_graphic())
            || !obj["token_type"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("bearer"))
        {
            return Err(Error::Auth);
        }
        let scope = obj["scope"].as_str().ok_or(Error::Account)?;
        let scopes = |s: &str| scope.split_ascii_whitespace().any(|name| name == s);
        if !scopes("media:read") {
            return Err(Error::Account);
        }
        let seconds = obj["expires_in"]
            .as_u64()
            .filter(|n| *n > 30)
            .ok_or(Error::Auth)?;
        let expires = Instant::now()
            .checked_add(Duration::from_secs(seconds - 30))
            .ok_or(Error::Auth)?;
        Ok(Self {
            token,
            write: scopes("media:write"),
            expires,
            last_get: Instant::now(),
        })
    }
}

fn account_id(response: Response) -> Result<i64> {
    if response.status != 200 {
        return Err(Error::Account);
    }
    response.json()["account"]["id"]
        .as_i64()
        .filter(|id| *id > 0)
        .ok_or(Error::Account)
}

/// Non-serializable, process-local capability bound to the account returned by
/// /users/settings, not the account the user hoped to select in the browser.
pub struct Session {
    api: Api,
    account: i64,
    access: Access,
}

impl Session {
    pub fn account_id(&self) -> i64 {
        self.account
    }
    pub fn can_write(&self) -> bool {
        self.access.write && self.access.expires > Instant::now()
    }
    /// Explicit read-only sessions only. The expected account is the numeric
    /// API account, never an identity inferred from a website or a fixture.
    pub(crate) fn watchlist_get(&mut self, account: i64, path: &str) -> Result<Response> {
        if self.account != account || self.access.write || self.access.expires <= Instant::now() {
            return Err(Error::Account);
        }
        // SIMKL: at most ten GETs per second, sequentially. This includes
        // /users/settings. Space starts, including after split requests.
        let interval = Duration::from_millis(101);
        if let Some(wait) = interval.checked_sub(self.access.last_get.elapsed()) {
            std::thread::sleep(wait);
        }
        self.access.last_get = Instant::now();
        if self.access.expires <= self.access.last_get {
            return Err(Error::Account);
        }
        let response = self.api.get(path, &self.access.token)?;
        if matches!(response.status, 401 | 403) {
            self.access.expires = Instant::now();
            return Err(Error::Account);
        }
        Ok(response)
    }

    pub(crate) fn write(&self, current: &Proposal) -> Result<Response> {
        if !self.can_write() {
            return Err(Error::Account);
        }
        self.api
            .post(current.endpoint(), &self.access.token, current.body())
    }

    pub(crate) fn lookup(&self, current: &Proposal) -> Result<Response> {
        // SIMKL V2 requires media:write for every POST, including this status read.
        if !self.can_write() {
            return Err(Error::Account);
        }
        let (path, body) = current.lookup_request();
        self.api.post(path, &self.access.token, &body)
    }

    /// Request revocation of this *new grant only*. RFC 7009 status 200 does
    /// not prove revocation; local credentials are dropped on every path.
    pub fn disconnect(self) -> Result<()> {
        let result = self
            .api
            .form("/oauth2/revoke", &[("token", &self.access.token)])?;
        if result.status != 200 {
            return Err(Error::Network);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;

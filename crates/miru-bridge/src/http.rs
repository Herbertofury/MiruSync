use crate::{Error, Result};
use serde_json::Value;
use std::time::Duration;
use ureq::Agent;
use zeroize::Zeroizing;

const USER_AGENT: &str = concat!("mirusync/", env!("CARGO_PKG_VERSION"));

pub(crate) struct Response {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub bytes: Zeroizing<Vec<u8>>,
}

impl Response {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }
}

/// No user-configurable base address, cookies, credentials in URLs, raw HTTP
/// errors or redirects (including redirects to another HTTPS host).
pub(crate) struct Api {
    agent: Agent,
    pub client_id: String,
}

impl Api {
    pub fn new(client_id: &str) -> Result<Self> {
        if client_id.is_empty()
            || client_id.len() > 256
            || !client_id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            || ["simkl_at_", "simkl_rt_", "simkl_cs_"]
                .iter()
                .any(|p| client_id.starts_with(p))
        {
            return Err(Error::ClientId);
        }
        let agent = configured().build().new_agent();
        Ok(Self {
            agent,
            client_id: client_id.to_owned(),
        })
    }

    pub fn url(&self, path: &str) -> String {
        let separator = if path.contains('?') { '&' } else { '?' };
        format!(
            "https://api.simkl.com{path}{separator}client_id={}&app-name=mirusync&app-version={}",
            self.client_id,
            env!("CARGO_PKG_VERSION")
        )
    }

    pub fn form(&self, path: &'static str, values: &[(&str, &str)]) -> Result<Response> {
        let form = Zeroizing::new(
            form_urlencoded::Serializer::new(String::new())
                .append_pair("client_id", &self.client_id)
                .extend_pairs(values)
                .finish(),
        );
        read(
            self.agent
                .post(format!("https://api.simkl.com{path}"))
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(form.as_str()),
        )
    }

    pub fn get(&self, path: &str, token: &str) -> Result<Response> {
        // A full watchlist can be much larger than a grant or receipt. Never
        // truncate rows: ask for narrower lists if a response exceeds budget.
        let list = path.starts_with("/sync/all-items");
        read_sized(
            self.agent
                .get(self.url(path))
                .header("Authorization", bearer(token)?)
                .call(),
            list,
        )
    }

    pub(crate) fn anime_catalog(&self, id: i64, episodes: bool) -> Result<Response> {
        if id <= 0 {
            return Err(Error::InvalidId);
        }
        let path = if episodes {
            format!("/anime/episodes/{id}")
        } else {
            format!("/anime/{id}")
        };
        // Public catalog: do not include a bearer, account, filenames, or local metadata.
        read_sized(self.agent.get(self.url(&path)).call(), episodes)
    }

    pub fn post(&self, path: &'static str, token: &str, payload: &Value) -> Result<Response> {
        read(
            self.agent
                .post(self.url(path))
                .header("Authorization", bearer(token)?)
                .header("Content-Type", "application/json")
                .send(payload.to_string().as_str()),
        )
    }
}

fn bearer(token: &str) -> Result<ureq::http::HeaderValue> {
    let mut h =
        ureq::http::HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| Error::Auth)?;
    h.set_sensitive(true);
    Ok(h)
}

fn read(
    res: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Response> {
    read_sized(res, false)
}

fn read_sized(
    res: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    list: bool,
) -> Result<Response> {
    let mut res = res.map_err(|_| Error::Network)?;
    let status = res.status().as_u16();
    let retry_after = res
        .headers()
        .get("Retry-After")
        .and_then(|s| s.to_str().ok()?.parse().ok());
    let bytes = res
        .body_mut()
        .with_config()
        .limit(if list { 32 << 20 } else { 1 << 20 })
        .read_to_vec()
        .map_err(|e| match e {
            ureq::Error::BodyExceedsLimit(_) if list && status == 200 => {
                Error::Watchlist(crate::import::ImportError::SplitRequired)
            }
            _ => Error::Network,
        })?;
    Ok(Response {
        status,
        retry_after,
        bytes: Zeroizing::new(bytes),
    })
}

fn configured() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(USER_AGENT)
}

#[cfg(test)]
impl Api {
    pub(crate) fn for_test_only(&mut self, endpoint: std::net::SocketAddr, trusted: Option<&[u8]>) {
        use ureq::{
            SendBody,
            http::Request,
            middleware::MiddlewareNext,
            tls::{Certificate, RootCerts, TlsConfig},
        };
        assert!(endpoint.ip().is_loopback());
        let mut config = configured().proxy(None).middleware(
            move |mut req: Request<SendBody>, next: MiddlewareNext| {
                assert_eq!(req.uri().scheme_str(), Some("https"));
                assert_eq!(req.uri().host(), Some("api.simkl.com"));
                *req.uri_mut() =
                    format!("https://{endpoint}{}", req.uri().path_and_query().unwrap())
                        .parse()
                        .unwrap();
                next.handle(req)
            },
        );
        if let Some(der) = trusted {
            let mut tls = TlsConfig::builder().root_certs(RootCerts::new_with_certs(&[
                Certificate::from_der(der).to_owned(),
            ]));
            if let Some(c) = self
                .agent
                .config()
                .tls_config()
                .unversioned_rustls_crypto_provider()
            {
                tls = tls.unversioned_rustls_crypto_provider(c.clone());
            }
            config = config.tls_config(tls.build());
        }
        self.agent = config.build().new_agent();
    }
}

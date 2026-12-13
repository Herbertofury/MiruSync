//! Explicit authenticated reads only. No web session, local imports, timers,
//! or outbound media mutations. Contract: https://api.simkl.org/guides/sync
use super::{ImportError, Preview, Read, TYPES};
use crate::{Error, Result, Session, now};
use miru_core::Library;
use serde_json::Value;

/// A process-local, read-only watchlist bound to an expected API account and
/// one local library. A fixture cannot seed its cursor or supply its responses.
pub struct Watchlist<'a> {
    library: &'a Library,
    view: Preview,
    retry_at_ms: i64,
}

impl<'a> Watchlist<'a> {
    /// Does not contact the provider or modify the library.
    pub fn new(library: &'a Library, account: i64) -> Result<Self> {
        Ok(Self {
            library,
            view: Preview::new(library, account)?,
            retry_at_ms: 0,
        })
    }

    /// Last complete result, even after an interrupted refresh. This returns
    /// None before the first full success, but Some for a verified empty list.
    pub fn view(&self) -> Option<&Preview> {
        self.view.has_baseline().then_some(&self.view)
    }

    /// Run on a worker thread. A fresh read-only authorization for the same
    /// account can resume a failed refresh; only success advances the cursor.
    pub fn refresh(&mut self, session: &mut Session) -> Result<&Preview> {
        let account = self.view.account();
        if session.account_id() != account {
            return Err(Error::Account);
        }
        if self.retry_at_ms > now()? {
            return Err(Error::Cooldown(self.retry_at_ms));
        }
        let mut pull = Pull {
            session,
            account,
            retry_at_ms: &mut self.retry_at_ms,
        };
        let activities = pull.get("/sync/activities")?;
        let mut batch = self.view.begin(self.library, account, &activities)?;
        while let Some(ticket) = batch.next_read() {
            let body = pull.fetch(ticket.read())?;
            // get() returns a body only for 200. Never turn an HTTP error
            // into an empty catalog, even if the server supplied {}.
            batch = batch.accept(account, &ticket, 200, &body)?;
        }
        batch.finish()?;
        Ok(&self.view)
    }
}

struct Pull<'a> {
    session: &'a mut Session,
    account: i64,
    retry_at_ms: &'a mut i64,
}

impl Pull<'_> {
    fn get(&mut self, path: &str) -> Result<Value> {
        let reply = self.session.watchlist_get(self.account, path)?;
        let body = reply.json();
        let code = body["error"].as_str();
        match reply.status {
            200 if body.get("error").is_none() => Ok(body),
            400 if code == Some("max_items") => Err(ImportError::SplitRequired.into()),
            412 => Err(Error::ClientId),
            429 => {
                let seconds = match code {
                    Some("rate_limit") => 1,
                    Some("user_limit_exceeded" | "app_limit_exceeded") => {
                        reply.retry_after.unwrap_or(86_400)
                    }
                    _ => reply.retry_after.unwrap_or(1),
                };
                let delay = i64::try_from(seconds.max(1)).unwrap_or(i64::MAX);
                *self.retry_at_ms = now()?.saturating_add(delay.saturating_mul(1000));
                Err(Error::Cooldown(*self.retry_at_ms))
            }
            _ => Err(Error::Network),
        }
    }

    fn fetch(&mut self, read: &Read) -> Result<Value> {
        let (catalog, query) = match read {
            Read::Baseline(c) => (Some(*c), String::new()),
            Read::AuditIds(c) => (Some(*c), "?extended=simkl_ids_only".to_owned()),
            Read::Delta { date_from } => (
                None,
                format!(
                    "?{}",
                    form_urlencoded::Serializer::new(String::new())
                        .append_pair("date_from", date_from)
                        .finish()
                ),
            ),
        };
        let mut combined = serde_json::Map::new();
        // Bounded refinement: combined delta -> catalog -> status. Never
        // repeat an oversized query or drop an oversized bucket.
        let mut pending = std::collections::VecDeque::from([(catalog, None::<&str>)]);
        while let Some((kind, status)) = pending.pop_front() {
            let suffix = match (kind, status) {
                (Some(c), Some(s)) => format!("/{}/{s}", c.name()),
                (Some(c), None) => format!("/{}", c.name()),
                (None, _) => String::new(),
            };
            let part = match self.get(&format!("/sync/all-items{suffix}{query}")) {
                Err(Error::Watchlist(ImportError::SplitRequired)) if status.is_none() => {
                    if let Some(c) = kind {
                        pending.extend(c.statuses().iter().map(|s| (Some(c), Some(*s))));
                    } else {
                        pending.extend(TYPES.map(|c| (Some(c), None)));
                    }
                    continue;
                }
                result => result?,
            };
            let Value::Object(parts) = part else {
                return Err(ImportError::Shape.into());
            };
            for (key, rows) in parts {
                let Value::Array(rows) = rows else {
                    return Err(ImportError::Shape.into());
                };
                if kind.is_some_and(|c| c.name() != key)
                    || status.is_some_and(|s| {
                        !matches!(read, Read::AuditIds(_)) && rows.iter().any(|r| r["status"] != s)
                    })
                {
                    return Err(ImportError::Shape.into());
                }
                combined
                    .entry(key)
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()
                    .ok_or(ImportError::Shape)?
                    .extend(rows);
            }
        }
        Ok(Value::Object(combined))
    }
}

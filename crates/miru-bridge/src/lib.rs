//! SIMKL delivery is deliberately separate from observation and local completion.
//! No network object is constructed until the user requests authorization.
#![forbid(unsafe_code)]

mod auth;
mod catalog;
mod http;
pub mod import;
mod queue;
mod simkl;
mod verify;

pub use auth::{Authorization, Session};
pub use catalog::{CatalogEpisode, review_anime_episode, review_anime_tvdb_episode};
pub use queue::{Bridge, Delivery, State};
pub use simkl::Proposal;
pub use verify::Readback;

use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

/// Opaque errors: never include request URLs, response bodies, library titles,
/// database parameters, provider messages or OAuth callback strings.
#[derive(Debug, Error)]
pub enum Error {
    #[error("cannot open or update the local SIMKL queue")]
    Storage(#[from] rusqlite::Error),
    #[error("cannot read the local MiruSync library")]
    Library(#[from] miru_core::Error),
    #[error("wrong file type or unsupported queue version")]
    Schema,
    #[error("expected positive numeric SIMKL account and title IDs")]
    InvalidId,
    #[error("resolve media type and individual episode numbering locally first")]
    Unresolved,
    #[error("local undo never removes provider history")]
    LocalOnly,
    #[error("event not found, changed, no longer live, or superseded")]
    Stale,
    #[error("tracking is paused or the title is excluded")]
    Private,
    #[error("different account, library, or confirmed mapping; review this event")]
    Conflict,
    #[error("already sent, uncertain outcome, cancelled, or no matching pending operation")]
    NotPending,
    #[error("verification requires an acknowledged or uncertain history write")]
    NotVerifiable,
    #[error("provider cooldown; do not try before Unix time {0} ms")]
    Cooldown(i64),
    #[error("cannot start a private loopback sign-in")]
    Loopback,
    #[error("invalid SIMKL desktop public client ID")]
    ClientId,
    #[error("sign-in expired, cancelled, or invalid; restart sign-in")]
    Auth,
    #[error("SIMKL did not grant the requested scope or confirm the expected account")]
    Account,
    #[error("SIMKL unreachable or invalid response; no verified result")]
    Network,
    #[error(transparent)]
    Watchlist(#[from] import::ImportError),
    #[error("check system date and time")]
    Clock,
}

pub type Result<T> = std::result::Result<T, Error>;

fn now() -> Result<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Clock)?
        .as_millis()
        .try_into()
        .map_err(|_| Error::Clock)
}

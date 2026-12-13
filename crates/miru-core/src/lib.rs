#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use std::{env, path::PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

mod identity;
mod storage;
pub use identity::{Identity, identify, is_video_filename};
pub use storage::Library;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("Library storage error: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("Library folder error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid {0}")]
    Invalid(&'static str),
    #[error("Observation at batch index {index}: {source}")]
    BatchObservation {
        index: usize,
        #[source]
        source: Box<Error>,
    },
    #[error("No such library entry: {0}")]
    Missing(i64),
    #[error("This title already belongs to a different entry")]
    Conflict,
    #[error("A selected item changed. Cancel and review the current library before applying.")]
    StaleReview,
    #[error("This file isn't a supported MiruSync library; it hasn't been migrated")]
    Unsupported,
    #[error("The database lock is unavailable. Reopen the library.")]
    Unavailable,
}

/// Shared by the desktop, background tracker and command-line tools.
/// Never silently put private data in the working directory.
pub fn default_db_path() -> Result<PathBuf> {
    let path = |key| {
        env::var_os(key)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    if let Some(p) = path("MIRUSYNC_DB") {
        return Ok(p);
    }
    #[cfg(windows)]
    let base = path("LOCALAPPDATA");
    #[cfg(target_os = "macos")]
    let base = path("HOME").map(|h| h.join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = path("XDG_DATA_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| path("HOME").map(|h| h.join(".local/share")));
    let base = base
        .filter(|p| p.is_absolute())
        .ok_or(Error::Invalid("data directory (specify MIRUSYNC_DB)"))?;
    Ok(base.join("MiruSync").join("library.sqlite3"))
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[repr(i64)]
pub enum MediaKind {
    Movie = 0,
    Anime = 1,
    Television = 2,
    #[default]
    Unknown = 3,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Playback {
    Playing,
    Paused,
    Buffering,
    Seeking,
    #[default]
    Stopped,
    Ended,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Observation {
    /// Application or website identifier, not a URL or file path.
    pub source: String,
    /// Stable player/session token; timestamps must increase within a session.
    pub session: String,
    pub title: String,
    pub series: Option<String>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub position_ms: u64,
    /// Zero means unknown. Never infer completion from a missing duration.
    pub duration_ms: u64,
    /// UTC Unix milliseconds at capture, not at ingestion.
    pub at_ms: i64,
    pub state: Playback,
    pub rate: f64,
    pub kind: MediaKind,
    /// Break the evidence chain without logging this sample or its metadata.
    pub excluded: bool,
}

impl Default for Observation {
    fn default() -> Self {
        Self {
            source: String::new(),
            session: String::new(),
            title: String::new(),
            series: None,
            season: None,
            episode: None,
            position_ms: 0,
            duration_ms: 0,
            at_ms: 0,
            state: Playback::Stopped,
            rate: 1.0,
            kind: MediaKind::Unknown,
            excluded: false,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    pub title: String,
    pub kind: MediaKind,
    pub year: Option<u32>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub episode_end: Option<u32>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub viewed_ms: u64,
    pub watched: bool,
    pub playing: bool,
    pub watching: bool,
    pub favorite: bool,
    pub updated_at_ms: i64,
}

impl Entry {
    pub fn coverage_percent(&self) -> f64 {
        if self.duration_ms == 0 {
            0.0
        } else {
            (100.0 * self.viewed_ms as f64 / self.duration_ms as f64).min(100.0)
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[repr(i64)]
pub enum Action {
    Watching = 0,
    Watched = 1,
    Unwatched = 2,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Event {
    pub id: i64,
    pub media_id: i64,
    pub action: Action,
    pub at_ms: i64,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub viewed_ms: u64,
}

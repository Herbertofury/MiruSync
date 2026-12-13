//! Read-only native playback adapters. Nothing runs until a caller opts in.
//!
//! `players()` is an explicit, metadata-free discovery request. Use the ID
//! it returns (not a process name or substring) with `Policy::selected`.
//! Keep the returned `Watcher` alive and drop it to unregister callbacks.
//! No transport controls, file scans, history, or network access are needed.

use miru_core::Observation;
use std::collections::BTreeSet;
use thiserror::Error;

#[cfg(any(windows, test))]
mod gsmtc_gate;

#[cfg(windows)]
#[path = "gsmtc.rs"]
mod platform;

#[cfg(any(unix, windows, test))]
mod session;

#[cfg(unix)]
mod mpv;
#[cfg(unix)]
pub use mpv::play_mpv;
#[cfg(not(unix))]
pub fn play_mpv(_path: &std::path::Path, _notify: impl FnMut(Observation)) -> Result<(), Error> {
    Err(Error::Unsupported)
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    #[error("Playback detection is disabled. Select at least one allowed player.")]
    Disabled,
    #[error("Select a local video file with a usable filename.")]
    File,
    #[error("Couldn't start mpv. Install mpv and make sure it's on PATH.")]
    MpvMissing,
    #[error("mpv didn't report video playback for the selected file.")]
    NoVideo,
    #[error("mpv playback failed or the private observation channel closed unexpectedly.")]
    Mpv,
    #[error("Native playback detection isn't available on this platform.")]
    Unsupported,
    #[error("Could not start the playback observer thread.")]
    Thread,
    #[error("The media session service failed (0x{0:08X}).")]
    System(u32),
    #[error("The media session service didn't respond in time.")]
    Timeout,
}

/// Disabled by default. Exclusions always override opt-in, including all-players mode.
#[derive(Default, Clone)]
pub struct Policy {
    all: bool,
    selected: BTreeSet<String>,
    ignored: BTreeSet<String>,
}

impl Policy {
    pub fn selected(players: impl IntoIterator<Item = String>) -> Self {
        Self {
            selected: players.into_iter().filter(|id| valid_id(id)).collect(),
            ..Self::default()
        }
    }

    /// Explicitly allow every current and future player, including browsers.
    pub fn all_players() -> Self {
        Self {
            all: true,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn ignore(mut self, player: impl Into<String>) -> Self {
        self.ignored.insert(player.into());
        self
    }

    pub fn allows(&self, id: &str) -> bool {
        valid_id(id) && (self.all || self.selected.contains(id)) && !self.ignored.contains(id)
    }
}

fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && !id.contains(['/', '\\', '?', '#']) && !id.contains(char::is_control)
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub struct Watcher;

    pub fn players() -> Result<Vec<String>, Error> {
        Err(Error::Unsupported)
    }

    pub(super) fn start(
        _policy: Policy,
        _notify: impl FnMut(Result<Observation, Error>) + Send + 'static,
    ) -> Result<Watcher, Error> {
        Err(Error::Unsupported)
    }
}

pub use platform::{Watcher, players};

/// Start a worker. Deliveries are serialized and may begin before this call
/// returns. Send observations to a queue rather than blocking the worker.
/// Stopping the watcher emits a final Stopped event for each active session.
pub fn watch(
    policy: Policy,
    notify: impl FnMut(Result<Observation, Error>) + Send + 'static,
) -> Result<Watcher, Error> {
    if !policy.all && !policy.selected.iter().any(|id| policy.allows(id)) {
        return Err(Error::Disabled);
    }
    platform::start(policy, notify)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_or_fully_ignored_never_touches_the_backend() {
        for policy in [
            Policy::default(),
            Policy::selected(vec![String::new(), "file:///local".into()]),
            Policy::selected(vec!["vlc".into()]).ignore("vlc"),
        ] {
            assert!(matches!(watch(policy, |_| panic!()), Err(Error::Disabled)));
        }
    }

    #[test]
    fn only_exact_ids_and_exclusions_win() {
        let policy = Policy::selected(vec!["vlc".into()]);
        assert!(policy.allows("vlc"));
        assert!(!policy.allows("vlc-beta"));
        assert!(!policy.allows("VLC"));
        let policy = Policy::all_players().ignore("vlc");
        assert!(!policy.allows("vlc"));
        assert!(policy.allows("other"));
        assert!(!policy.allows("https://private.invalid"));
        assert!(!policy.allows("abc\nxyz"));
    }
}

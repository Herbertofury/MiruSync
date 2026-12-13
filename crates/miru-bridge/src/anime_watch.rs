//! An interactive, event-driven Windows watch for exactly one reviewed anime episode.
//! The library handle is kept on one thread, and the detector never performs SQLite or HTTP work.

use crate::Result;
use std::path::PathBuf;

pub(super) struct Request<'a> {
    pub path: PathBuf,
    pub account: i64,
    pub media: i64,
    pub title: i64,
    pub episode: u32,
    pub client: &'a str,
    pub player: &'a str,
}

#[cfg(not(windows))]
pub(super) fn run(request: Request<'_>) -> Result<()> {
    let Request {
        path,
        account,
        media,
        title,
        episode,
        client,
        player,
    } = request;
    let _ = (path, account, media, title, episode, client, player);
    Err("Supervised native anime watch currently requires Windows.".into())
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::{prompt, with_session};
    use miru_bridge::{Bridge, Proposal, State, review_anime_episode};
    use miru_core::{Library, MediaKind, Observation};
    use miru_detection::{Error as DetectorError, Policy};
    use std::{
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc::{TrySendError, sync_channel},
        },
    };

    enum Message {
        Observation(std::result::Result<Observation, DetectorError>),
        Stop,
    }

    pub(super) fn run(r: Request<'_>) -> Result<()> {
        let policy = Policy::selected([r.player.to_owned()]);
        if !policy.allows(r.player) || !miru_detection::players()?.iter().any(|id| id == r.player) {
            return Err(
                "Open one player and use its exact current ID from miru-tool players.".into(),
            );
        }
        let library = Library::open(&r.path)?;
        let item = library.get(r.media)?;
        if item.kind != MediaKind::Anime
            || !matches!(item.season, None | Some(1))
            || item.episode != Some(r.episode)
            || item.episode_end.is_some()
        {
            return Err("Select one local anime episode with the same native episode number; no ranges, specials, or guessed season mapping.".into());
        }
        let remote = review_anime_episode(r.client, r.title, r.episode)?;
        println!(
            "Local media #{}: {:?}, episode {}",
            item.id, item.title, r.episode
        );
        println!(
            "SIMKL #{}: {:?}, episode {} ({:?})",
            remote.simkl_title_id, remote.title, remote.number, remote.episode_title
        );
        println!(
            "Account {} · player {:?}. Confirm the exact cour and episode. Nothing sends without a proven completion.",
            r.account, r.player
        );
        let phrase = format!("WATCH {} {} {} {}", r.account, r.media, r.title, r.episode);
        if !prompt(
            &phrase,
            "watch this first play-through and allow one history write",
        )? {
            return Ok(());
        }
        let mut queue = r.path.into_os_string();
        queue.push(".simkl.sqlite3");
        let mut bridge = Bridge::open(&library, Path::new(&queue))?;
        with_session(r.client, true, |session| {
            if session.account_id() != r.account {
                return Err("Different API account; no watcher started and nothing sent.".into());
            }
            bridge.enable_anime(r.account, r.media, r.title, r.episode)?;
            match wait_for_completion(&library, &mut bridge, r.account, r.media, policy) {
                Ok(Some(proposal)) => {
                    println!(
                        "Proven local completion staged: event #{}. One send attempt.",
                        proposal.event().id
                    );
                    let result = bridge.send_anime(session, r.account, &proposal);
                    let released = bridge.finish_anime(r.account, r.media);
                    let result = result?;
                    println!("SIMKL receipt: {result:?}");
                    released?;
                    match result {
                        State::Acknowledged => {
                            println!("This is an acceptance receipt, not independent episode readback.");
                            Ok(())
                        }
                        State::Unknown => Err("The write may have landed. Inspect the exact episode with verify; no blind retry.".into()),
                        _ => Err("No confirmed write. Check queue status and cooldown before a reviewed retry.".into()),
                    }
                }
                Ok(None) => {
                    bridge.disable_anime(r.account, r.media)?;
                    println!("Stopped before sending.");
                    Ok(())
                }
                Err(error) => {
                    if bridge.disable_anime(r.account, r.media).is_err() {
                        eprintln!(
                            "Could not clear one-shot consent. Inspect status or use anime-dismiss before restarting."
                        );
                    }
                    Err(error)
                }
            }
        })
    }

    fn wait_for_completion(
        library: &Library,
        bridge: &mut Bridge<'_>,
        account: i64,
        media: i64,
        policy: Policy,
    ) -> Result<Option<Proposal>> {
        let (tx, rx) = sync_channel(64);
        let stopped = Arc::new(AtomicBool::new(false));
        let overflow = Arc::new(AtomicBool::new(false));

        let interrupt = Arc::clone(&stopped);
        let wake = tx.clone();
        ctrlc::set_handler(move || {
            interrupt.store(true, Ordering::Release);
            let _ = wake.try_send(Message::Stop);
        })?;

        let buffer_lost = Arc::clone(&overflow);
        let listener = miru_detection::watch(policy, move |event| {
            if let Err(TrySendError::Full(_)) = tx.try_send(Message::Observation(event)) {
                buffer_lost.store(true, Ordering::Release);
            }
        })?;
        println!(
            "Watching the confirmed episode in the selected player. Ctrl+C stops without sending unless a write is already in flight."
        );

        let result = loop {
            if stopped.load(Ordering::Acquire) {
                break Ok(None);
            }
            if overflow.load(Ordering::Acquire) {
                break Err("Playback evidence interrupted; no upload.".into());
            }
            match rx.recv() {
                Ok(Message::Observation(Ok(sample))) => {
                    let item = library.observe_for_anime(media, &sample)?;
                    if item.is_some_and(|e| e.watched) {
                        if let Some(proposal) = bridge.stage_anime(account, media)? {
                            break Ok(Some(proposal));
                        }
                        break Err("No verified first completion; nothing sent.".into());
                    }
                }
                Ok(Message::Observation(Err(e))) => break Err(e.into()),
                Ok(Message::Stop) => break Ok(None),
                Err(_) => break Err("The player observer closed. Nothing sent.".into()),
            }
        };
        // The detector does not run during the potentially slow network write.
        drop(listener);
        if overflow.load(Ordering::Acquire) {
            return Err("Playback evidence interrupted; no upload.".into());
        }
        if stopped.load(Ordering::Acquire) {
            return Ok(None);
        }
        result
    }
}

#[cfg(windows)]
pub(super) fn run(r: Request<'_>) -> Result<()> {
    windows::run(r)
}

//! One reviewed event or a supervised one-episode Windows watch. No background uploader.
#![forbid(unsafe_code)]

mod anime_watch;
mod snapshot;

use miru_bridge::import::Watchlist;
use miru_bridge::{Authorization, Bridge, Proposal, Readback, Session, State};
use miru_core::{Action, Library};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = "MiruBridge • SIMKL
Local only:
  miru-bridge snapshot-preview FIXTURE.json
  miru-bridge events LIBRARY
  miru-bridge anime-items LIBRARY
  miru-bridge preview LIBRARY EVENT SIMKL_ID
  miru-bridge stage LIBRARY ACCOUNT EVENT SIMKL_ID --confirmed
  miru-bridge rematch LIBRARY ACCOUNT EVENT OLD_SIMKL_ID NEW_SIMKL_ID --confirmed
  miru-bridge status LIBRARY ACCOUNT
  miru-bridge cancel LIBRARY ACCOUNT EVENT
  miru-bridge anime-dismiss LIBRARY ACCOUNT MEDIA

Online, in an interactive terminal only:
  miru-bridge account PUBLIC_CLIENT_ID
  miru-bridge anime-catalog SIMKL_ID EPISODE PUBLIC_CLIENT_ID
  miru-bridge anime-catalog-tvdb SIMKL_ID TVDB_SEASON TVDB_EPISODE PUBLIC_CLIENT_ID
  miru-bridge anime-watch LIBRARY ACCOUNT MEDIA SIMKL_ID EPISODE PUBLIC_CLIENT_ID PLAYER_ID
  miru-bridge watchlist-preview ACCOUNT PUBLIC_CLIENT_ID
  miru-bridge send LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID
  miru-bridge verify LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID

Snapshot preview reads only the chosen fixture and prints review-only JSON.
LIBRARY is an existing MiruCore database. Use numeric SIMKL IDs, never tokens.
Watchlist preview reads private titles through the API, separate from website sign-in.
For sign-in use a SIMKL V2 desktop client with http://127.0.0.1/auth/simkl.
Check the exact title, episode and account before confirming. Stage never sends.
A manual send requires a fresh one-session grant and final confirmation.
Anime catalog review uses only a public ID and number, never library titles.
Anime watch is an opt-in Windows command for one fresh, mapped episode and one exact player.
It stops after one delivery attempt; no auto-resend or background daemon.";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("MiruBridge: {e}");
            ExitCode::FAILURE
        }
    }
}

fn id(value: &str) -> Result<i64> {
    value
        .parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or("Expected a positive numeric ID.".into())
}

fn episode_number(value: &str) -> Result<u32> {
    u32::try_from(id(value)?).map_err(|_| "Expected a positive anime episode number.".into())
}

fn library_path(value: &str) -> Result<std::path::PathBuf> {
    let path = Path::new(value)
        .canonicalize()
        .map_err(|_| "Supply an existing MiruSync library.")?;
    if !path.is_file() || path.metadata()?.len() == 0 {
        return Err("Expected a nonempty library file.".into());
    }
    Ok(path)
}

fn interactive_only() -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("Online commands require an interactive terminal.".into());
    }
    Ok(())
}

fn with_session<T>(
    client: &str,
    write: bool,
    work: impl FnOnce(&mut Session) -> Result<T>,
) -> Result<T> {
    interactive_only()?;
    let auth = Authorization::begin(client, write)?;
    let permission = if write { "read + write" } else { "read only" };
    println!("SIMKL API · {permission}. Separate from the MiruBrowse website session.");
    println!(
        "Open {} in your system browser on this computer. Link expires in five minutes.",
        auth.local_url()
    );
    println!("MiruBridge requests revocation of this temporary grant when done.");
    let mut session = auth.finish()?;
    let result = work(&mut session);
    if session.disconnect().is_err() {
        eprintln!(
            "Could not submit sign-out. Review Connected Apps at https://simkl.com/settings/connected-apps/"
        );
    }
    result
}

fn prompt(command: &str, action: &str) -> Result<bool> {
    print!("Type {command} to {action}, or Enter to finish: ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(answer.trim() == command)
}

fn watchlist(client: &str, account: i64) -> Result<()> {
    // No on-disk library, sidecar, or bridge writer in this command.
    let library = Library::memory()?;
    let mut list = Watchlist::new(&library, account)?;
    loop {
        let reconnect = with_session(client, false, |session| {
            if session.account_id() != account {
                return Err("Different API account signed in. No watchlist requested.".into());
            }
            loop {
                let view = match list.refresh(session) {
                    Ok(view) => view,
                    Err(miru_bridge::Error::Account) => return Ok(true),
                    Err(err) => return Err(err.into()),
                };
                println!("SIMKL API account {account} · read-only · no local import");
                if view.items().is_empty() && view.missing_details().is_empty() {
                    println!("No watchlist items.");
                }
                for (key, item) in view.items() {
                    let flag = if view.possible_removals().contains(key) {
                        " [possibly removed; retained for review]"
                    } else {
                        ""
                    };
                    println!(
                        "{} #{}  {}  {:?}{flag}",
                        key.catalog.name(),
                        key.simkl_id,
                        item.status,
                        item.title
                    );
                }
                for key in view.missing_details() {
                    println!(
                        "{} #{}  [details missing]",
                        key.catalog.name(),
                        key.simkl_id
                    );
                }
                if !prompt("refresh", "check for changes")? {
                    return Ok(false);
                }
            }
        })?;
        if !reconnect {
            return Ok(());
        }
        eprintln!("SIMKL API authorization ended. No partial results were applied.");
        if !prompt("reconnect", "authorize the same account again")? {
            return Err("Preview stopped before the read finished.".into());
        }
    }
}

fn show(proposal: &Proposal) {
    let year = proposal
        .year()
        .map(|n| n.to_string())
        .unwrap_or_else(|| "year unknown".into());
    println!(
        "Event {}: {:?} ({year}, {:?}) → SIMKL #{}\nPOST {}\n{}",
        proposal.event().id,
        proposal.title(),
        proposal.kind(),
        proposal.simkl_id(),
        proposal.endpoint(),
        proposal.body()
    );
    if proposal.event().action == Action::Watching {
        println!(
            "Live presence uses the current playhead. SIMKL may finish a prior session.\nOnly proceed if that is intended. No automatic pause or stop is sent."
        );
    }
}

fn run(args: &[&str]) -> Result<()> {
    match args {
        [] | ["-h" | "--help"] => {
            println!("{HELP}");
            return Ok(());
        }
        ["snapshot-preview", fixture] => {
            let report = snapshot::report(Path::new(fixture))?;
            io::stdout().lock().write_all(&report)?;
            return Ok(());
        }
        ["watchlist-preview", account, client] => {
            let account = id(account)?;
            return watchlist(client, account);
        }
        ["account", client] => {
            return with_session(client, false, |session| {
                println!("SIMKL account: {}", session.account_id());
                Ok(())
            });
        }
        ["anime-catalog-tvdb", title, season, episode, client] => {
            interactive_only()?;
            let (season, episode) = (episode_number(season)?, episode_number(episode)?);
            let page = miru_bridge::review_anime_tvdb_episode(client, id(title)?, season, episode)?;
            println!(
                "TVDB S{season:02}E{episode:02} → SIMKL anime #{} {:?} episode {}: {:?}",
                page.simkl_title_id, page.title, page.number, page.episode_title
            );
            println!(
                "Verified cross-reference in the public catalog only; no local edits or provider writes."
            );
            return Ok(());
        }
        ["anime-catalog", title, episode, client] => {
            interactive_only()?;
            let page =
                miru_bridge::review_anime_episode(client, id(title)?, episode_number(episode)?)?;
            println!(
                "SIMKL anime #{}  {:?}  episode {}: {:?}",
                page.simkl_title_id, page.title, page.number, page.episode_title
            );
            println!("Public catalog evidence only; there is no local match or account write.");
            return Ok(());
        }
        [
            "anime-watch",
            path,
            account,
            media,
            title,
            episode,
            client,
            player,
        ] => {
            interactive_only()?;
            return anime_watch::run(anime_watch::Request {
                path: library_path(path)?,
                account: id(account)?,
                media: id(media)?,
                title: id(title)?,
                episode: episode_number(episode)?,
                client,
                player,
            });
        }
        ["events" | "anime-items", _]
        | ["preview", _, _, _]
        | ["rematch", _, _, _, _, _, "--confirmed"]
        | ["stage", _, _, _, _, "--confirmed"]
        | ["status", _, _]
        | ["cancel", _, _, _]
        | ["anime-dismiss", _, _, _]
        | ["send" | "verify", _, _, _, _, _] => {}
        _ => return Err(HELP.into()),
    }
    let path = library_path(args[1])?;
    let library = Library::open(&path)?;
    if args[0] == "events" {
        for event in library.events(0)? {
            let entry = library.get(event.media_id)?;
            println!(
                "{}  {:?}  media={}  {:?}  {:?}  year={:?} season={:?} episode={:?} through={:?}  {}",
                event.id,
                event.action,
                entry.id,
                entry.title,
                entry.kind,
                entry.year,
                entry.season,
                entry.episode,
                entry.episode_end,
                event.at_ms
            );
        }
        return Ok(());
    }
    if args[0] == "anime-items" {
        for entry in library
            .list()?
            .into_iter()
            .filter(|e| e.kind == miru_core::MediaKind::Anime)
        {
            println!(
                "media={}  {:?}  year={:?} season={:?} episode={:?} through={:?} watched={}",
                entry.id,
                entry.title,
                entry.year,
                entry.season,
                entry.episode,
                entry.episode_end,
                entry.watched
            );
        }
        return Ok(());
    }
    let mut file = path.into_os_string();
    file.push(".simkl.sqlite3");
    let mut bridge = Bridge::open(&library, Path::new(&file))?;
    match args {
        ["preview", _, event, title] => show(&bridge.preview(id(event)?, id(title)?)?),
        ["status", _, account] => {
            for entry in bridge.deliveries(id(account)?)? {
                println!(
                    "Event {} → SIMKL #{}  {:?}  attempts={}  retry_at_ms={}",
                    entry.event_id, entry.simkl_id, entry.state, entry.attempts, entry.retry_at_ms
                );
            }
        }
        ["rematch", _, account, event, previous, next, "--confirmed"] => {
            let replacement = bridge.preview(id(event)?, id(next)?)?;
            bridge.rematch(id(account)?, id(previous)?, &replacement)?;
            show(&replacement);
            println!(
                "Account {account} • SIMKL #{previous} → #{next}. Still pending. No SIMKL request."
            );
        }
        ["anime-dismiss", _, account, media] => {
            bridge.finish_anime(id(account)?, id(media)?)?;
            println!(
                "One-shot consent cleared. Existing queue entries are unchanged. No SIMKL request."
            );
        }
        ["cancel", _, account, event] => {
            bridge.cancel(id(account)?, id(event)?)?;
            println!("Cancelled locally. No SIMKL request.");
        }
        ["stage", _, account, event, title, "--confirmed"] => {
            let proposal = bridge.preview(id(event)?, id(title)?)?;
            show(&proposal);
            println!(
                "Account {account} • {:?} (local queue only)",
                bridge.stage(id(account)?, &proposal)?
            );
        }
        ["verify", _, account, event, title, client] => {
            let account = id(account)?;
            let proposal = bridge.verification_target(account, id(event)?, id(title)?)?;
            println!(
                "Check current SIMKL status for this original delivery. No resend or history change. SIMKL requires write scope for this POST."
            );
            println!("POST /sync/watched • account {account}, event {event}, SIMKL #{title}");
            with_session(client, true, |session| {
                let result = bridge.verify(session, account, &proposal)?;
                println!(
                    "{}",
                    match result {
                        Readback::WatchedSameSecond =>
                            "Watched on SIMKL at the same UTC second as your local event.",
                        Readback::Watched =>
                            "Watched on SIMKL. A matching timestamp was not confirmed.",
                        Readback::NotWatched => "SIMKL did not show this item as watched.",
                        Readback::NoMatch => "SIMKL could not match the selected ID.",
                        Readback::Inconclusive =>
                            "The response did not establish this item's watch state.",
                    }
                );
                println!(
                    "This cannot identify who recorded a watch. Delivery status was not changed."
                );
                Ok(())
            })?;
        }
        ["send", _, account, event, title, client] => {
            let account = id(account)?;
            let proposal = bridge.preview(id(event)?, id(title)?)?;
            bridge.ready(account, &proposal)?;
            with_session(client, true, |session| {
                if session.account_id() != account {
                    return Err("Different account signed in. Nothing sent.".into());
                }
                bridge.ready(account, &proposal)?;
                show(&proposal);
                let expected = format!("SEND {account} {event} {title}");
                print!(
                    "Send this one event to account {account}? Type {expected} to send, or Enter to cancel: "
                );
                io::stdout().flush()?;
                let mut answer = String::new();
                io::stdin().read_line(&mut answer)?;
                if answer.trim() != expected {
                    return Err("Cancelled. Event remains staged.".into());
                }
                let state = bridge.send(session, account, &proposal)?;
                println!("SIMKL result: {state:?}");
                match state {
                    State::Acknowledged => {}
                    State::Unknown => return Err("Check SIMKL manually. No blind retry.".into()),
                    _ => {
                        return Err(
                            "No acknowledgement. Check the local queue before retrying.".into()
                        );
                    }
                }
                Ok(())
            })?;
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

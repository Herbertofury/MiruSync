//! Local diagnostics and explicit, player-scoped tracking. No provider contact.
#[cfg(windows)]
use miru_core::Playback;
use miru_core::{Library, Observation};
use std::{
    env,
    error::Error,
    fs::File,
    io::{self, BufRead, Write},
    path::Path,
    process::ExitCode,
};

type Failure = Box<dyn Error>;

const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

const HELP: &str = "MiruSync offline diagnostics\n\
    miru-tool --version (-V)\n\
    miru-tool --help (-h)\n\
    miru-tool list <database>\n\
    miru-tool add <database> <title>\n\
    miru-tool threshold <database> <1-100>\n\
    miru-tool replay <database> <observations.jsonl>\n\
    miru-tool mpv <database> <local-file>\n\
    miru-tool backup <database> <new-snapshot>\n\
    miru-tool restore <snapshot> <new-database>\n\
    miru-tool players\n\
    miru-tool watch <database> <exact-player-id>\n\
    Replay uses one transaction. Use a disposable database; no provider contact.";

fn run(args: Vec<String>, mut out: impl Write) -> Result<(), Failure> {
    match args.as_slice() {
        [] => writeln!(out, "{HELP}")?,
        [help] if help == "--help" || help == "-h" => writeln!(out, "{HELP}")?,
        [flag] if flag == "--version" || flag == "-V" => writeln!(out, "{VERSION}")?,
        [command, path] if command == "list" => list(Path::new(path), &mut out)?,
        [command] if command == "players" => {
            for id in miru_detection::players()? {
                writeln!(out, "{id}")?;
            }
        }
        [command, path, player] if command == "watch" => watch(path, player, &mut out)?,
        [command, path, file] if command == "mpv" => play_local(path, file, &mut out)?,
        [command, path, target] if command == "backup" => {
            if !Path::new(path).is_file() {
                return Err("No library exists at the supplied path.".into());
            }
            Library::open(path)?.backup_to(target)?;
            writeln!(
                out,
                "Wrote new library snapshot. Live sessions and provider queues were not copied."
            )?;
        }
        [command, source, path] if command == "restore" => {
            Library::restore_to(source, path)?;
            writeln!(
                out,
                "Restored to a new local database. No existing file was replaced."
            )?;
        }
        [command, path, title] if command == "add" => {
            let item = Library::open(path)?.add(title)?;
            writeln!(out, "Added {}: {}", item.id, item.title)?;
        }
        [command, path, percent] if command == "threshold" => {
            let library = Library::open(path)?;
            library.set_threshold(percent.parse()?)?;
            writeln!(out, "Completion threshold: {}%", library.threshold()?)?;
        }
        [command, path, source] if command == "replay" => {
            // Check all fixture syntax before changing local progress.
            let file = io::BufReader::new(File::open(source)?);
            let events = parse_events(file)?;
            let library = Library::open(path)?;
            let accepted = match library.replay_observations(events.iter().map(|(_, event)| event))
            {
                Err(miru_core::Error::BatchObservation { index, source }) => {
                    let (line, _) = &events[index];
                    return Err(format!(
                        "Observation on line {line} was rejected; replay rolled back: {source}"
                    )
                    .into());
                }
                result => result?,
            };
            writeln!(
                out,
                "Applied {accepted}/{} observations offline.",
                events.len()
            )?;
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

#[cfg(windows)]
enum TrackingEvent {
    Observation(Result<Observation, miru_detection::Error>),
    Stop,
}

#[cfg(windows)]
fn watch(path: &str, player: &str, out: &mut impl Write) -> Result<(), Failure> {
    if player.is_empty() || player.chars().any(char::is_control) {
        return Err("Supply one exact non-empty player ID from the players command.".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = tx.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(TrackingEvent::Stop);
    })?;
    let listener = miru_detection::watch(
        miru_detection::Policy::selected(vec![player.to_owned()]),
        move |event| {
            let _ = tx.send(TrackingEvent::Observation(event));
        },
    )?;
    let library = Library::open(path)?;
    writeln!(
        out,
        "Tracking only {player}. Press Ctrl+C to stop. No provider requests."
    )?;
    out.flush()?;
    let result: Result<(), Failure> = loop {
        match rx.recv() {
            Ok(TrackingEvent::Observation(Ok(event))) => match library.observe(&event) {
                Ok(_) | Err(miru_core::Error::Invalid(_)) => {}
                Err(error) => break Err(error.into()),
            },
            Ok(TrackingEvent::Observation(Err(error))) => break Err(error.into()),
            Ok(TrackingEvent::Stop) | Err(_) => break Ok(()),
        }
    };
    // Dropping the worker joins its shutdown; persist only terminal events
    // after the user asks to stop, not queued "still playing" events.
    drop(listener);
    result?;
    for event in rx.try_iter() {
        if let TrackingEvent::Observation(Ok(event)) = event
            && event.state == Playback::Stopped
        {
            library.observe(&event)?;
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn watch(_path: &str, _player: &str, _out: &mut impl Write) -> Result<(), Failure> {
    Err(miru_detection::Error::Unsupported.into())
}

#[cfg(unix)]
fn play_local(db: &str, file: &str, out: &mut impl Write) -> Result<(), Failure> {
    let file = Path::new(file);
    if !file.is_file() {
        return Err("Select one local media file.".into());
    }
    let library = Library::open(db)?;
    writeln!(
        out,
        "Tracking only the selected local file in mpv. No provider requests."
    )?;
    let mut failure = None;
    let player = miru_detection::play_mpv(file, |event| {
        if failure.is_none() {
            match library.observe(&event) {
                Ok(_) | Err(miru_core::Error::Invalid(_)) => {}
                Err(error) => failure = Some(error),
            }
        }
    });
    if let Some(error) = failure {
        return Err(error.into());
    }
    player?;
    Ok(())
}

#[cfg(not(unix))]
fn play_local(_db: &str, _file: &str, _out: &mut impl Write) -> Result<(), Failure> {
    Err(miru_detection::Error::Unsupported.into())
}

fn parse_events(file: impl BufRead) -> Result<Vec<(usize, Observation)>, Failure> {
    let mut events = Vec::new();
    for (index, line) in file.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let event = serde_json::from_str(&line)
            .map_err(|error| format!("Invalid observation on line {}: {error}", index + 1))?;
        events.push((index + 1, event));
    }
    Ok(events)
}

fn list(path: &Path, out: &mut impl Write) -> Result<(), Failure> {
    if !path.is_file() {
        return Err("No library exists at the supplied path.".into());
    }
    for item in Library::open(path)?.list()? {
        writeln!(
            out,
            "{}\t{}\t{:.2}% viewed\t{} ms position",
            item.id,
            if item.watched {
                "watched"
            } else if item.watching {
                "watching"
            } else {
                "planned"
            },
            item.coverage_percent(),
            item.position_ms,
        )?;
        writeln!(out, "  {}", item.title)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(env::args().skip(1).collect(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("MiruSync: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_error_reports_the_source_line_instead_of_partially_parsing() {
        let mut fixture = io::Cursor::new(b"\n{\n");
        match parse_events(&mut fixture) {
            Ok(_) => panic!("unexpected success"),
            Err(error) => assert!(error.to_string().contains("line 2")),
        }
    }

    #[test]
    fn help_is_available_without_creating_a_database() {
        let mut output = Vec::new();
        run(vec!["--help".into()], &mut output).unwrap();
        assert!(
            String::from_utf8(output)
                .unwrap()
                .contains("offline diagnostics")
        );
    }
}

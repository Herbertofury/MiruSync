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

const HELP: &str = "MiruSync offline diagnostics\n\
    miru-tool list <database>\n\
    miru-tool add <database> <title>\n\
    miru-tool threshold <database> <1-100>\n\
    miru-tool replay <database> <observations.jsonl>\n\
    miru-tool players\n\
    miru-tool watch <database> <exact-player-id>\n\
    Replay only against a disposable database; this command does not contact providers.";

fn run(args: Vec<String>, mut out: impl Write) -> Result<(), Failure> {
    match args.as_slice() {
        [] => writeln!(out, "{HELP}")?,
        [help] if help == "--help" || help == "-h" => writeln!(out, "{HELP}")?,
        [command, path] if command == "list" => list(Path::new(path), &mut out)?,
        [command] if command == "players" => {
            for id in miru_detection::players()? {
                writeln!(out, "{id}")?;
            }
        }
        [command, path, player] if command == "watch" => watch(path, player, &mut out)?,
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
            let mut accepted = 0usize;
            for event in &events {
                if library.observe(event)?.is_some() {
                    accepted += 1;
                }
            }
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
            Ok(TrackingEvent::Observation(Ok(event))) => {
                if let Err(error) = library.observe(&event) {
                    break Err(error.into());
                }
            }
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

fn parse_events(file: impl BufRead) -> Result<Vec<Observation>, Failure> {
    let mut events = Vec::new();
    for (index, line) in file.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let event = serde_json::from_str(&line)
            .map_err(|error| format!("Invalid observation on line {}: {error}", index + 1))?;
        events.push(event);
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

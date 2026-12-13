//! Local-only operator interface for pre-existing calendar files.
use miru_calendar::{
    Audience, Calendar, Filter, Kind, Quarter, ReminderPolicy, Snapshot, Timestamp, simkl,
};
use std::{env, error::Error, fs, process::ExitCode};

const USAGE: &str = "MiruCalendar · local files only
Usage: miru-calendar INPUT.json --zone America/Denver [options]
  --simkl anime|television|movie  Read a local SIMKL v2 file rather than a snapshot
  --from YYYY-MM-DD               Inclusive first local day
  --through YYYY-MM-DD            Inclusive last local day
  --kind anime|television|movie   Release category
  --source PROVIDER               Require an originating report (e.g. simkl)
  --returning                     Season 2 or later, episode 1
  --audience all|followed|watching|watchlist
  --season YYYY-QUARTER           Anime releases: winter, spring, summer, fall
  --search TEXT                   Match any reported title or episode
  --confirmed                     Only unambiguous, explicitly confirmed releases
  --ics NEW.ics                   Export the filtered agenda without overwriting files
  --alarm MINUTES                 Include future alarms for confirmed, followed exact times
  --alarm-reported                Also allow provider-reported times
  --alarm-unfollowed              Also allow releases outside personal lists";

fn kind(value: &str) -> Result<Kind, &'static str> {
    match value {
        "anime" => Ok(Kind::Anime),
        "television" | "tv" => Ok(Kind::Television),
        "movie" => Ok(Kind::Movie),
        _ => Err("Expected anime, television or movie"),
    }
}
fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let Some(input) = args.next() else {
        println!("{USAGE}");
        return Ok(());
    };
    if matches!(input.as_str(), "-h" | "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    let mut f = Filter::default();
    let (mut simkl_kind, mut zone, mut output, mut policy) = (None, None, None, None);
    let (mut reported, mut unfollowed) = (false, false);
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--confirmed" => {
                f.confirmed_only = true;
                continue;
            }
            "--returning" => {
                f.returning_only = true;
                continue;
            }
            "--alarm-reported" => {
                reported = true;
                continue;
            }
            "--alarm-unfollowed" => {
                unfollowed = true;
                continue;
            }
            _ => {}
        }
        let value = args.next().ok_or("Missing option value; see --help")?;
        match flag.as_str() {
            "--simkl" => simkl_kind = Some(kind(&value)?),
            "--source" => {
                f.source = Some(
                    serde_json::from_value(serde_json::Value::String(value.to_ascii_lowercase()))
                        .map_err(|_| "Unknown provider")?,
                )
            }
            "--from" => f.from = Some(value.parse()?),
            "--through" => f.through = Some(value.parse()?),
            "--kind" => f.kind = Some(kind(&value)?),
            "--audience" => {
                f.audience = match value.as_str() {
                    "all" => Audience::All,
                    "followed" => Audience::Followed,
                    "watching" => Audience::Watching,
                    "watchlist" => Audience::Watchlist,
                    _ => return Err("Unknown audience; see --help".into()),
                }
            }
            "--season" => {
                let (year, q) = value.split_once('-').ok_or("Expected YYYY-season")?;
                let q = match q {
                    "winter" => Quarter::Winter,
                    "spring" => Quarter::Spring,
                    "summer" => Quarter::Summer,
                    "fall" => Quarter::Fall,
                    _ => return Err("Unknown season; see --help".into()),
                };
                f.anime_quarter = Some((year.parse()?, q));
            }
            "--search" => f.search = value,
            "--zone" => zone = Some(value),
            "--ics" => output = Some(value),
            "--alarm" => policy = Some(ReminderPolicy::new(value.parse()?)?),
            _ => return Err("Invalid option; see --help".into()),
        }
    }
    if let Some(p) = policy.as_mut() {
        p.include_reported = reported;
        p.include_unfollowed = unfollowed;
    } else if reported || unfollowed {
        return Err("Alarm options require --alarm MINUTES".into());
    }
    if policy.is_some() && output.is_none() {
        return Err("--alarm requires --ics".into());
    }
    let zone = zone.ok_or("Specify --zone with an IANA name, e.g. America/Denver")?;
    let bytes = fs::read(input)?;
    let snapshot = match simkl_kind {
        Some(kind) => Snapshot {
            reports: simkl::parse_v2(kind, &bytes)?,
            ..Snapshot::default()
        },
        None => Snapshot::from_json(&bytes)?,
    };
    let calendar = Calendar::new(snapshot)?;
    let agenda = calendar.agenda(&zone, &f)?;
    println!("{} releases · {zone}", agenda.items().len());
    for item in agenda.items() {
        let release = item.release;
        let report = release.preferred();
        let time = item.local.as_ref().map_or("date only".to_owned(), |t| {
            t.strftime("%H:%M %:z").to_string()
        });
        let sources = release
            .providers()
            .into_iter()
            .map(|p| p.name())
            .collect::<Vec<_>>()
            .join(" + ");
        let label = report.label().replace(['\r', '\n', '\t'], " ");
        let status = if release.conflict() {
            "Conflicting".into()
        } else {
            format!("{:?}", report.confidence)
        };
        println!(
            "{} · {} · {} · {} · {}",
            item.day, time, label, status, sources
        );
    }
    if let Some(path) = output {
        let generated = Timestamp::now();
        agenda.export_new(path, generated, policy)?;
        let count = policy.map_or(0, |p| agenda.reminders(generated, p).len());
        println!("Private iCalendar export saved. Display alarms included: {count}.");
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("MiruCalendar: {err}");
            ExitCode::FAILURE
        }
    }
}

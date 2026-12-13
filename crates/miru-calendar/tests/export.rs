use miru_calendar::{Calendar, Confidence, Filter, Kind, ReminderPolicy, Snapshot, Timestamp};
use std::{fs, process::Command};
use tempfile::tempdir;

fn fixture() -> Snapshot {
    Snapshot::from_json(include_bytes!("../fixtures/releases.json")).unwrap()
}
fn stamp() -> Timestamp {
    "2027-01-01T00:00:00Z".parse().unwrap()
}

#[test]
fn utc_starts_all_day_precision_private_status_and_explicit_alarms() {
    let c = Calendar::new(fixture()).unwrap();
    let a = c.agenda("America/Denver", &Filter::default()).unwrap();
    let plain = a.icalendar(stamp(), None).unwrap();
    assert!(plain.starts_with("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n"));
    assert!(plain.ends_with("END:VCALENDAR\r\n"));
    assert!(!plain.contains("VALARM"));
    assert_eq!(plain.matches("BEGIN:VEVENT\r\n").count(), 4);
    assert_eq!(plain.matches("DTSTAMP:20270101T000000Z\r\n").count(), 4);
    assert!(plain.contains("DTSTART;VALUE=DATE:20270314\r\n"));
    assert!(plain.contains("DTSTART:20270314T090000Z\r\n"));
    assert!(plain.contains("DTSTART:20270315T003000Z\r\n"));
    assert_eq!(plain.matches("CLASS:PRIVATE\r\n").count(), 4);
    assert_eq!(plain.matches("STATUS:CONFIRMED\r\n").count(), 3);
    assert_eq!(plain.matches("STATUS:TENTATIVE\r\n").count(), 1);
    assert!(plain.contains("[Estimated]"));
    let policy = ReminderPolicy::new(30).unwrap();
    let reminders = a.reminders(stamp(), policy);
    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].at.to_string(), "2027-03-14T08:30:00Z");
    assert!(a.reminders(reminders[0].at, policy).is_empty());
    let alarms = a.icalendar(stamp(), Some(policy)).unwrap();
    assert_eq!(alarms.matches("BEGIN:VALARM\r\n").count(), 1);
    assert!(alarms.contains("TRIGGER:-PT30M\r\n"));
    let all = ReminderPolicy {
        include_unfollowed: true,
        ..policy
    };
    assert_eq!(a.reminders(stamp(), all).len(), 2);
    assert!(ReminderPolicy::new(0).is_err());
}

#[test]
fn reports_need_opt_in_and_estimates_cannot_raise_alerts() {
    let mut s = fixture();
    s.reports.remove(1);
    let c = Calendar::new(s).unwrap();
    let a = c
        .agenda(
            "UTC",
            &Filter {
                kind: Some(Kind::Anime),
                ..Default::default()
            },
        )
        .unwrap();
    let mut policy = ReminderPolicy::new(15).unwrap();
    assert!(a.reminders(stamp(), policy).is_empty());
    policy.include_reported = true;
    assert_eq!(a.reminders(stamp(), policy).len(), 1);
    assert!(
        a.icalendar(stamp(), Some(policy))
            .unwrap()
            .contains("[Reported]")
    );
}

#[test]
fn escape_multibyte_titles_and_never_allow_component_injection() {
    let mut s = fixture();
    s.reports.truncate(1);
    s.reports[0].title = format!(
        "{}; test, slash\\\r\nEND:VEVENT\r\nBEGIN:VALARM",
        "光✨".repeat(120)
    );
    s.reports[0].confidence = Confidence::Confirmed;
    let c = Calendar::new(s).unwrap();
    let out = c
        .agenda("UTC", &Filter::default())
        .unwrap()
        .icalendar(stamp(), None)
        .unwrap();
    assert!(out.split("\r\n").all(|line| line.len() <= 75));
    assert!(!out.replace("\r\n", "").contains(['\n', '\r']));
    assert_eq!(
        out.split("\r\n")
            .filter(|&line| line == "END:VEVENT")
            .count(),
        1
    );
    assert!(!out.contains("\r\nBEGIN:VALARM"));
    let unfolded = out.replace("\r\n ", "");
    assert!(unfolded.contains(&"光✨".repeat(120)));
    assert!(unfolded.contains(r"\; test\, slash\\\nEND:VEVENT\nBEGIN:VALARM"));
    assert!(unfolded.contains(c.releases()[0].uid()));
}

#[test]
fn sharing_the_same_path_or_exporting_an_empty_filter_never_damages_a_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("agenda.ics");
    let c = Calendar::new(fixture()).unwrap();
    let a = c.agenda("UTC", &Filter::default()).unwrap();
    a.export_new(&path, stamp(), None).unwrap();
    let expected = fs::read(&path).unwrap();
    assert!(
        a.export_new(&path, stamp(), Some(ReminderPolicy::new(30).unwrap()))
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), expected);
    let empty = c
        .agenda(
            "UTC",
            &Filter {
                search: "Impossible!".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let missing = dir.path().join("empty.ics");
    assert!(empty.export_new(&missing, stamp(), None).is_err());
    assert!(!missing.exists());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn real_cli_can_read_a_snapshot_filter_it_and_export_a_calendar() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("agenda.ics");
    let output = Command::new(env!("CARGO_BIN_EXE_miru-calendar"))
        .args([
            "fixtures/releases.json",
            "--zone",
            "America/Denver",
            "--audience",
            "followed",
            "--confirmed",
            "--ics",
        ])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(out.contains("2 releases"));
    assert!(out.contains("SIMKL + AniList"));
    assert!(out.contains("date only"));
    assert_eq!(
        fs::read_to_string(path)
            .unwrap()
            .matches("BEGIN:VEVENT")
            .count(),
        2
    );
}

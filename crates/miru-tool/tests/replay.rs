use miru_core::{Action, Library, Observation, Playback};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn sample(time: u64, position: u64, state: Playback) -> Observation {
    Observation {
        source: "replay-fixture".into(),
        session: "fixture-a".into(),
        title: "Synthetic Replay S01E01".into(),
        at_ms: time as i64,
        position_ms: position,
        duration_ms: 10_000,
        state,
        ..Observation::default()
    }
}

fn fixture(file: &Path, samples: &[Observation]) {
    // Include blank lines so the CLI must report physical source lines.
    let mut jsonl = String::from("\n");
    for s in samples {
        jsonl.push_str(&serde_json::to_string(s).unwrap());
        jsonl.push_str("\n\n");
    }
    fs::write(file, jsonl).unwrap();
}

fn replay(database: &Path, file: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_miru-tool"))
        .arg("replay")
        .arg(database)
        .arg(file)
        .output()
        .unwrap()
}

#[test]
fn late_invalid_timeline_does_not_apply_prefix_to_reopened_library() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("replay.sqlite");
    let file = dir.path().join("test.jsonl");
    let library = Library::open(&db).unwrap();
    let keep = library.add("Existing synthetic title").unwrap();
    drop(library);
    fixture(
        &file,
        &[
            sample(0, 0, Playback::Playing),
            sample(1_000, 15_000, Playback::Playing),
        ],
    );
    let result = replay(&db, &file);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let library = Library::open(&db).unwrap();
    assert_eq!(library.list().unwrap(), [keep]);
    assert!(library.events(0).unwrap().is_empty());
    assert_eq!(library.next_playback_expiry_ms().unwrap(), None);
    assert!(String::from_utf8(result.stderr).unwrap().contains("line 4"));
}

#[test]
fn successful_replay_preserves_counts_and_does_not_duplicate_watched() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("replay.sqlite");
    let file = dir.path().join("test.jsonl");
    let mut events = (0..=5)
        .map(|n| sample(n * 1000, n * 1000, Playback::Playing))
        .collect::<Vec<_>>();
    events.push(sample(6000, 5000, Playback::Stopped));
    fixture(&file, &events);
    let first = replay(&db, &file);
    assert!(first.status.success(), "{:?}", first);
    assert!(
        String::from_utf8(first.stdout)
            .unwrap()
            .contains("Applied 7/7")
    );
    let db_first = Library::open(&db).unwrap();
    let first = db_first.list().unwrap();
    assert!(first[0].watched && !first[0].playing);
    assert_eq!(first[0].viewed_ms, 5_000);
    let journal = db_first.events(0).unwrap();
    assert_eq!(
        journal.iter().map(|e| e.action).collect::<Vec<_>>(),
        [Action::Watching, Action::Watched]
    );
    let second = replay(&db, &file);
    assert!(second.status.success(), "{:?}", second);
    assert!(
        String::from_utf8(second.stdout)
            .unwrap()
            .contains("Applied 0/7")
    );
    assert_eq!(db_first.list().unwrap(), first);
    assert_eq!(db_first.events(0).unwrap(), journal);
}

#[test]
fn replay_cannot_take_over_a_current_player_session() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("replay.sqlite");
    let file = dir.path().join("test.jsonl");
    let live = Library::open(&db).unwrap();
    let active = live
        .observe(&sample(0, 0, Playback::Playing))
        .unwrap()
        .unwrap();
    let prior = live.events(0).unwrap();
    let independent = Observation {
        session: "offline-first".into(),
        title: "Synthetic Other E01".into(),
        ..sample(0, 0, Playback::Playing)
    };
    fixture(&file, &[independent, sample(1000, 1000, Playback::Playing)]);
    let result = replay(&db, &file);
    let row = live.get(active.id).unwrap();
    assert!(
        row.playing,
        "a finished replay must not stop the active player"
    );
    assert_eq!(row, active);
    assert_eq!(live.list().unwrap(), [active]);
    assert_eq!(live.events(0).unwrap(), prior);
    assert!(!result.status.success(), "{:?}", result);
    assert!(result.stdout.is_empty());
    let message = String::from_utf8(result.stderr).unwrap();
    assert!(
        message.contains("line 4") && message.contains("active player"),
        "{message}"
    );
}

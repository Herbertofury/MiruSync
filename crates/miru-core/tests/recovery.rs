//! Exercise SQLite recovery without relying on normal Drop or process shutdown.
use miru_core::{Action, Library, Observation, Playback};
use std::{
    env, fs,
    path::Path,
    process::{self, Command},
};

fn sample(position_ms: u64) -> Observation {
    Observation {
        source: "fixture-player".into(),
        session: "restarted".into(),
        title: "Fixture E08".into(),
        duration_ms: 20_000,
        position_ms,
        at_ms: position_ms as i64,
        state: Playback::Playing,
        ..Default::default()
    }
}

#[test]
fn abrupt_exit_preserves_commits_but_not_half_updates_or_missing_time() {
    const CHILD: &str = "MIRUSYNC_TEST_ABRUPT_EXIT_CHILD";
    const SENTINEL: &str = ".miru-test-disposable";
    const DATABASE: &str = "abrupt.sqlite";
    if env::var_os(CHILD).is_some() {
        // Only the child runs here, in an empty fixture directory owned by this test.
        assert!(Path::new(SENTINEL).is_file() && !Path::new(DATABASE).exists());
        let l = Library::open(DATABASE).unwrap();
        l.observe(&sample(0)).unwrap();
        l.observe(&sample(5_000)).unwrap();
        let abandoned = rusqlite::Connection::open(DATABASE).unwrap();
        abandoned
            .execute_batch("BEGIN IMMEDIATE; UPDATE media SET watched=1, position_ms=20000;")
            .unwrap();
        // Intentionally skip SQLite connection close, rollback and lease cleanup.
        process::exit(81);
    }
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(SENTINEL), []).unwrap();
    let child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "abrupt_exit_preserves_commits_but_not_half_updates_or_missing_time",
        ])
        .env(CHILD, "1")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        child.status.code(),
        Some(81),
        "{}",
        String::from_utf8_lossy(&child.stderr)
    );
    assert!(dir.path().join("abrupt.sqlite-wal").is_file());
    let recovered = Library::open(dir.path().join(DATABASE)).unwrap();
    let original = recovered.list().unwrap();
    assert_eq!(original.len(), 1);
    let entry = &original[0];
    assert_eq!(entry.position_ms, 5_000);
    assert_eq!(entry.viewed_ms, 5_000);
    assert!(!entry.watched);
    assert_eq!(recovered.events(0).unwrap().len(), 1);
    let first = recovered.observe(&sample(10_000)).unwrap().unwrap();
    assert_eq!(first.viewed_ms, 5_000);
    let second = recovered.observe(&sample(15_000)).unwrap().unwrap();
    assert!(second.watched);
    assert_eq!(second.viewed_ms, 10_000);
    assert_eq!(recovered.events(1).unwrap().len(), 1);
    assert_eq!(recovered.event(2).unwrap().action, Action::Watched);
}

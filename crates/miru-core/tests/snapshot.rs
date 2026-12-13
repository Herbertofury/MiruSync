use miru_core::{Library, Observation, Playback};
use std::fs;
use tempfile::tempdir;

#[test]
fn active_wal_snapshot_preserves_history_but_not_session_or_later_writes() {
    let dir = tempdir().unwrap();
    let live = dir.path().join("live.sqlite");
    let backup = dir.path().join("snapshot.sqlite");
    let restore = dir.path().join("restored.sqlite");
    let l = Library::open(&live).unwrap();
    let mut o = Observation {
        source: "player".into(),
        session: "active-session-must-not-leak".into(),
        title: "Example (2024)".into(),
        duration_ms: 10_000,
        state: Playback::Playing,
        ..Observation::default()
    };
    let id = l.observe(&o).unwrap().unwrap().id;
    o.position_ms = 6000;
    o.at_ms = 6000;
    l.observe(&o).unwrap();
    l.set_threshold(90).unwrap();
    l.add_alias(id, "Ejemplo (2024)").unwrap();
    l.backup_to(&backup).unwrap();
    assert!(l.get(id).unwrap().playing);
    l.add("Later").unwrap();
    let before = fs::read(&backup).unwrap();
    assert!(!String::from_utf8_lossy(&before).contains("active-session-must-not-leak"));
    Library::restore_to(&backup, &restore).unwrap();
    assert_eq!(before, fs::read(&backup).unwrap());
    let restored = Library::open(&restore).unwrap();
    assert_eq!(restored.library_id().unwrap(), l.library_id().unwrap());
    assert_eq!(restored.threshold().unwrap(), 90);
    assert_eq!(restored.add("Ejemplo (2024)").unwrap().id, id);
    let e = restored.get(id).unwrap();
    assert!(e.watched && !e.playing && e.viewed_ms == 6000);
    assert_eq!(restored.list().unwrap().len(), 1);
    assert_eq!(restored.events(0).unwrap(), l.events(0).unwrap());
}

#[test]
fn rejects_existing_files_or_sidecars_and_unrelated_databases() {
    let dir = tempdir().unwrap();
    let backup = dir.path().join("backup");
    let target = dir.path().join("target");
    let foreign = dir.path().join("foreign");
    let library = Library::memory().unwrap();
    library.backup_to(&backup).unwrap();
    fs::write(&target, b"untouched").unwrap();
    assert!(library.backup_to(&target).is_err());
    assert!(Library::restore_to(&backup, &target).is_err());
    assert_eq!(fs::read(&target).unwrap(), b"untouched");
    fs::write(dir.path().join("orphan-wal"), b"old transaction").unwrap();
    assert!(Library::restore_to(&backup, dir.path().join("orphan")).is_err());
    rusqlite::Connection::open(&foreign).unwrap().execute_batch(
        "PRAGMA application_id=1296650837; PRAGMA user_version=1; CREATE TABLE lookalike(id int);").unwrap();
    let dest = dir.path().join("new");
    assert!(Library::restore_to(&foreign, &dest).is_err());
    assert!(!dest.exists());
}

#[test]
fn a_well_formed_database_with_fictitious_coverage_does_not_restore() {
    let dir = tempdir().unwrap();
    let backup = dir.path().join("backup");
    let dest = dir.path().join("destination");
    let l = Library::memory().unwrap();
    l.add("Fixture movie (2024)").unwrap();
    l.backup_to(&backup).unwrap();
    {
        let db = rusqlite::Connection::open(&backup).unwrap();
        db.execute("UPDATE media SET viewed_ms=5000, duration_ms=10000", [])
            .unwrap();
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
    }
    let before = fs::read(&backup).unwrap();
    assert!(Library::restore_to(&backup, &dest).is_err());
    assert!(!dest.exists());
    assert_eq!(before, fs::read(&backup).unwrap());
}

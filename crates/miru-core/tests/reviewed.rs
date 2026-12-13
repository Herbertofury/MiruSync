use miru_core::{Action, Error, Library, MediaKind, Observation, Playback};
use tempfile::tempdir;

#[test]
fn two_connections_reject_stale_review_and_roll_back_earlier_rows_and_events() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("review.sqlite");
    let ui = Library::open(&path).unwrap();
    let tracker = Library::open(&path).unwrap();
    let rows = ui.add_many(&["Birch", "River S02E03"]).unwrap();
    // A concurrent correction after the UI's final read, but before its write.
    tracker.rename(rows[1].id, "River S02E04").unwrap();
    assert!(
        matches!(
            ui.set_watched_reviewed(&rows, true),
            Err(Error::StaleReview)
        ),
        "A stale selection marked the corrected episode"
    );
    assert!(tracker.events(0).unwrap().is_empty());
    assert!(!tracker.get(rows[0].id).unwrap().watched);
    let rows = ui.list().unwrap();
    tracker.set_kind(rows[0].id, MediaKind::Anime).unwrap();
    assert!(matches!(
        ui.set_watched_reviewed(&rows, true),
        Err(Error::StaleReview)
    ));
    assert!(tracker.events(0).unwrap().is_empty());
    let rows = ui.list().unwrap();
    tracker.set_watched(rows[1].id, true).unwrap();
    let events = tracker.events(0).unwrap();
    assert!(matches!(
        ui.set_watched_reviewed(&rows, true),
        Err(Error::StaleReview)
    ));
    assert_eq!(tracker.events(0).unwrap(), events);
    assert!(!tracker.get(rows[0].id).unwrap().watched);
}

#[test]
fn reviewed_status_respects_playback_noop_and_explicit_undo() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("other.sqlite");
    let ui = Library::open(&path).unwrap();
    let tracker = Library::open(&path).unwrap();
    let previous = ui.add("Dawn (2025)").unwrap();
    tracker.set_position(previous.id, 1_234).unwrap();
    tracker.set_favorite(previous.id, true).unwrap();
    let no_op = ui.set_watched_reviewed(&[previous], false).unwrap();
    assert!(no_op.is_empty(), "no-op rows should not count as updated");
    assert!(tracker.events(0).unwrap().is_empty());
    let mut sample = Observation {
        title: "Dawn (2025)".into(),
        source: "movie-player".into(),
        session: "dawn-1".into(),
        at_ms: 1000,
        duration_ms: 10_000,
        state: Playback::Playing,
        ..Default::default()
    };
    tracker.observe(&sample).unwrap();
    sample.position_ms = 9_500;
    sample.at_ms += 9_500;
    let completed = tracker.observe(&sample).unwrap().unwrap();
    assert!(
        completed.watched,
        "marking an unwatched title unwatched must not suppress later auto-completion"
    );
    let updated = ui
        .set_watched_reviewed(std::slice::from_ref(&completed), false)
        .unwrap();
    assert_eq!(updated.len(), 1);
    assert!(updated[0].favorite && !updated[0].watched);
    assert_eq!(updated[0].position_ms, completed.position_ms);
    assert_eq!(updated[0].viewed_ms, completed.viewed_ms);
    assert!(ui.set_watched_reviewed(&updated, false).unwrap().is_empty());
    sample.at_ms += 500;
    sample.position_ms += 500;
    assert!(!tracker.observe(&sample).unwrap().unwrap().watched);
    assert_eq!(
        tracker
            .events(0)
            .unwrap()
            .iter()
            .filter(|e| e.action == Action::Unwatched)
            .count(),
        1
    );
}

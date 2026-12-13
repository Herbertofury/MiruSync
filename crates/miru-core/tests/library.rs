use miru_core::{Action, Error, Library, MediaKind, Observation, Playback, identify};
use std::sync::{Arc, Barrier};
use tempfile::tempdir;

fn observation(at: i64, pos: u64) -> Observation {
    Observation {
        source: "demo".into(),
        session: "session".into(),
        title: "Blue Hour S02E09".into(),
        at_ms: at,
        position_ms: pos,
        duration_ms: 20_000,
        state: Playback::Playing,
        ..Default::default()
    }
}

#[test]
fn title_variants_and_boundaries() {
    let l = Library::memory().unwrap();
    let tv = l
        .add(r"C:\private\[Group] Blue.Hour.S02E09.1080p.WEB-DL.mkv")
        .unwrap();
    assert_eq!(
        (&*tv.title, tv.season, tv.episode, tv.kind),
        ("Blue Hour", Some(2), Some(9), MediaKind::Television)
    );
    for title in [
        "Blue Hour S2E9",
        "blue hour 2x09",
        "BLUE HOUR Season 2 Episode 9 - New Dawn",
        "Blue Hour S02E09 [Dual Audio]",
    ] {
        assert_eq!(l.add(title).unwrap().id, tv.id, "{title}");
    }
    assert_ne!(l.add("Blue Hour S1E9").unwrap().id, tv.id);
    assert_ne!(l.add("Blue Hour S2E10").unwrap().id, tv.id);
    assert_ne!(l.add("Blue Hour S02E09-E10").unwrap().id, tv.id);
    let special = identify("滝の上 OVA 2").unwrap();
    assert_eq!((special.season, special.episode), (Some(0), Some(2)));
    let anime = identify("[Encoding] 滝の上 - 123v2 [1080p].mkv").unwrap();
    assert_eq!(
        (anime.kind, anime.season, anime.episode),
        (MediaKind::Anime, None, Some(123))
    );
    let double = identify("Blue Hour S02E09E10.mkv").unwrap();
    assert_eq!(double.episode_end, Some(10));
    assert!(identify("Blue Hour S02E09-E08.mkv").is_err());
    let old = l.add("Dune (1984)").unwrap();
    let new = l.add("Dune.2021.BluRay.4k.mkv").unwrap();
    assert_ne!(old.id, new.id);
    assert_eq!(new.year, Some(2021));
    assert_ne!(l.add("Dune").unwrap().id, new.id);
    assert_ne!(l.add("K-On!").unwrap().id, l.add("K-On").unwrap().id);
    assert_eq!(l.add("Cafe\u{301}").unwrap().id, l.add("Café").unwrap().id);
    assert!(identify("Episode 6").is_err());
    assert!(identify("https://example.invalid/abc?access_token=123").is_err());
}

#[test]
fn metadata_prioritizes_episode_not_an_entire_season() {
    let l = Library::memory().unwrap();
    let e = l
        .observe(&Observation {
            title: "A New Day".into(),
            series: Some("Blue Hour".into()),
            season: Some(2),
            episode: Some(9),
            ..observation(0, 0)
        })
        .unwrap()
        .unwrap();
    assert_eq!(e.id, l.add("Blue Hour S2E9").unwrap().id);
    let title = l.add("Blue Hour").unwrap();
    l.set_watched(e.id, true).unwrap();
    assert!(!l.get(title.id).unwrap().watched);
}

#[test]
fn durable_coverage_journal_aliases_and_no_credit_across_processes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("data").join("db");
    let (id, key) = {
        let l = Library::open(&path).unwrap();
        l.observe(&observation(0, 0)).unwrap();
        let e = l.observe(&observation(5000, 5000)).unwrap().unwrap();
        l.rename(e.id, "Glitter S02E09").unwrap();
        l.add_alias(e.id, "Brillo S02E09").unwrap();
        l.set_favorite(e.id, true).unwrap();
        (e.id, l.library_id().unwrap())
    };
    let l = Library::open(&path).unwrap();
    assert_eq!(key, l.library_id().unwrap());
    assert_eq!(l.add("Brillo S02E09").unwrap().id, id);
    assert!(!l.get(id).unwrap().playing);
    let e = l.observe(&observation(10_000, 10_000)).unwrap().unwrap();
    assert_eq!(e.id, id);
    assert!(e.favorite && e.watching && !e.watched);
    assert_eq!((&*e.title, e.viewed_ms), ("Glitter", 5000));
    assert!(
        l.observe(&observation(15_000, 15_000))
            .unwrap()
            .unwrap()
            .watched
    );
    assert_eq!(l.events(0).unwrap().len(), 2);
    assert_eq!(l.events(1).unwrap()[0].action, Action::Watched);
    assert_eq!(l.list().unwrap().len(), 1);
}

#[test]
fn manual_bookmark_does_not_count_as_playback() {
    let l = Library::memory().unwrap();
    let id = l.add("Movie").unwrap().id;
    let e = l.set_position(id, 3600000).unwrap();
    assert_eq!(e.position_ms, 3600000);
    assert!(!e.watched && !e.watching && !e.playing);
    assert_eq!(e.viewed_ms, 0);
    assert!(l.events(0).unwrap().is_empty());
}

#[test]
fn invalid_bulk_and_conflicting_corrections_roll_back() {
    let l = Library::memory().unwrap();
    let a = l.add("First").unwrap().id;
    let b = l.add("Second").unwrap().id;
    assert!(matches!(l.rename(a, "Second"), Err(Error::Conflict)));
    assert_eq!(l.get(a).unwrap().title, "First");
    assert!(l.set_watched_many(&[a, b, 500], true).is_err());
    assert!(l.events(0).unwrap().is_empty());
    assert!(l.list().unwrap().iter().all(|e| !e.watched));
    l.set_watched_many(&[a, b, a], true).unwrap();
    assert_eq!(l.events(0).unwrap().len(), 2);
}

#[test]
fn other_apps_and_newer_schema_untouched() {
    for setup in [
        "CREATE TABLE other(id INT);",
        "PRAGMA user_version=99;",
        "PRAGMA application_id=57;",
    ] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("foreign.sqlite");
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(setup)
            .unwrap();
        let original = std::fs::read(&path).unwrap();
        assert!(matches!(Library::open(&path), Err(Error::Unsupported)));
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
}

#[test]
fn competing_writers_publish_exactly_once() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("db");
    let a = Library::open(&path).unwrap();
    let b = Library::open(&path).unwrap();
    let barrier = Arc::new(Barrier::new(2));
    let writer = |l: Library, name: &'static str| {
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            for n in 0..=2 {
                barrier.wait();
                l.observe(&Observation {
                    session: name.into(),
                    ..observation(n * 5000, n as u64 * 5000)
                })
                .unwrap();
            }
        })
    };
    let t1 = writer(a, "first");
    let t2 = writer(b, "second");
    t1.join().unwrap();
    t2.join().unwrap();
    let check = Library::open(&path).unwrap();
    assert_eq!(check.list().unwrap().len(), 1);
    assert_eq!(check.list().unwrap()[0].viewed_ms, 10_000);
    assert_eq!(check.events(0).unwrap().len(), 2);
}

#[test]
fn alias_cannot_bypass_tracking_exclusion() {
    let l = Library::memory().unwrap();
    let e = l.add("Blue Hour S02E09").unwrap();
    l.add_alias(e.id, "Brillo S02E09").unwrap();
    assert!(!l.is_title_ignored(e.id).unwrap());
    l.set_title_ignored("Brillo S02E09", true).unwrap();
    assert!(l.is_title_ignored(e.id).unwrap());
    assert!(l.observe(&observation(0, 0)).unwrap().is_none());
    assert!(l.events(0).unwrap().is_empty());
}

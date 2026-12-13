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

#[test]
fn uncapped_transactional_title_import_preserves_identity_and_order() {
    let l = Library::memory().unwrap();
    assert!(l.add_many(&["Incoming", "", "Later"]).is_err());
    assert!(l.list().unwrap().is_empty());
    let mut titles = (1..=2001)
        .map(|n| format!("Large Fixture E{n}"))
        .collect::<Vec<_>>();
    titles.push("Large Fixture E02".into());
    let items = l
        .add_many(&titles.iter().map(String::as_str).collect::<Vec<_>>())
        .unwrap();
    assert_eq!(items.len(), 2002);
    assert_eq!(items[1].id, items[2001].id);
    assert_eq!(items[2000].episode, Some(2001));
    assert_eq!(l.list().unwrap().len(), 2001);
    assert!(l.events(0).unwrap().is_empty());
}

#[test]
fn failed_journal_write_rolls_back_coverage_and_can_retry_same_sample() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.sqlite");
    let l = Library::open(&path).unwrap();
    let id = l.observe(&observation(0, 0)).unwrap().unwrap().id;
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_completion BEFORE INSERT ON journal WHEN NEW.action=1
        BEGIN SELECT RAISE(ABORT, 'test interrupted write'); END;",
    )
    .unwrap();
    assert!(l.observe(&observation(10000, 10000)).is_err());
    assert_eq!(l.get(id).unwrap().viewed_ms, 0);
    assert!(l.latest_completion(id).unwrap().is_none());
    db.execute_batch("DROP TRIGGER reject_completion;").unwrap();
    let e = l.observe(&observation(10000, 10000)).unwrap().unwrap();
    assert!(e.watched);
    assert_eq!(e.viewed_ms, 10000);
    assert_eq!(l.events(0).unwrap().len(), 2);
}

#[test]
fn explicit_episode_can_still_use_matching_local_season_and_range() {
    let l = Library::memory().unwrap();
    let e = l
        .observe(&Observation {
            series: Some("Blue Hour".into()),
            episode: Some(9),
            title: "Blue Hour S02E09-E10".into(),
            ..observation(0, 0)
        })
        .unwrap()
        .unwrap();
    assert_eq!(e.season, Some(2));
    assert_eq!(e.episode_end, Some(10));
    assert_eq!(e.id, l.add("Blue Hour S02E09-E10").unwrap().id);
    assert_ne!(e.id, l.add("Blue Hour E09").unwrap().id);
}

#[cfg(unix)]
#[test]
fn private_history_defaults_to_owner_only_on_unix() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let path = dir.path().join("profile").join("history.sqlite");
    let l = Library::open(&path).unwrap();
    l.add("Private item").unwrap();
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
    assert_eq!(
        path.parent()
            .unwrap()
            .metadata()
            .unwrap()
            .permissions()
            .mode()
            & 0o077,
        0
    );
}

#[test]
fn manual_category_survives_spelling_correction_and_input_metadata() {
    let l = Library::memory().unwrap();
    let film = l.add("Evenning").unwrap();
    assert_eq!(film.kind, MediaKind::Unknown);
    l.set_kind(film.id, MediaKind::Movie).unwrap();
    l.rename(film.id, "Evening").unwrap();
    assert_eq!(l.add("Evenning").unwrap().kind, MediaKind::Movie);
    assert_eq!(l.add("Evening").unwrap().id, film.id);
    let show = l.add("Blue Hour S02E09").unwrap();
    l.set_kind(show.id, MediaKind::Anime).unwrap();
    assert!(l.set_kind(show.id, MediaKind::Movie).is_err());
    assert_eq!(l.events(0).unwrap().len(), 0);
    let e = l.observe(&observation(0, 0)).unwrap().unwrap();
    assert_eq!(e.kind, MediaKind::Anime);
    assert_eq!((e.season, e.episode), (Some(2), Some(9)));
}

#[test]
fn native_import_filename_filter_tracks_the_identity_parser() {
    use miru_core::is_video_filename;
    for name in [
        "Fixture #1.mkv",
        r"C:\Film\Title.MP4",
        "動画.webm",
        "/video/Part 1.avi",
    ] {
        assert!(is_video_filename(name), "{name}");
        assert!(identify(name).is_ok());
    }
    for name in [
        "",
        ".mp4",
        "cover.jpg",
        "Movie.mp4.exe",
        "https://example.invalid/path.mp4",
        "url?key=foo.mp4",
        "titles.srt",
    ] {
        assert!(!is_video_filename(name), "{name}");
    }
}

#[test]
fn replay_journal_failure_rolls_back_all_preceding_observations() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("replay.sqlite");
    let l = Library::open(&path).unwrap();
    let keep = l.add("Existing synthetic title").unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_completion BEFORE INSERT ON journal WHEN NEW.action=1
         BEGIN SELECT RAISE(ABORT, 'test interrupted batch'); END;",
    )
    .unwrap();
    let samples = [observation(0, 0), observation(10_000, 10_000)];
    let error = l.replay_observations(&samples).unwrap_err();
    assert!(matches!(
        error,
        miru_core::Error::BatchObservation { index: 1, source }
            if matches!(*source, miru_core::Error::Storage(_))
    ));
    assert_eq!(l.list().unwrap(), [keep]);
    assert!(l.events(0).unwrap().is_empty());
    assert_eq!(l.next_playback_expiry_ms().unwrap(), None);
    db.execute_batch("DROP TRIGGER reject_completion;").unwrap();
    assert_eq!(l.replay_observations(&samples).unwrap(), 2);
    assert_eq!(l.replay_observations(&samples).unwrap(), 0);
    assert_eq!(l.events(0).unwrap().len(), 2);
}

#[test]
fn replay_clears_only_its_own_leases_before_returning() {
    let l = Library::memory().unwrap();
    let active = l.observe(&observation(0, 0)).unwrap().unwrap();
    let mut samples = [observation(0, 0), observation(10_000, 10_000)];
    for sample in &mut samples {
        sample.source = "offline-fixture".into();
        sample.title = "Synthetic Separate E01".into();
    }
    assert_eq!(l.replay_observations(&samples).unwrap(), 2);
    assert!(l.get(active.id).unwrap().playing);
    let other = l
        .list()
        .unwrap()
        .into_iter()
        .find(|e| e.id != active.id)
        .unwrap();
    assert!(!other.playing);
    assert!(other.watched);
    assert_eq!((other.position_ms, other.viewed_ms), (10_000, 10_000));
    let journal = l.events(0).unwrap();
    assert_eq!(journal.len(), 3);
    assert_eq!(l.replay_observations(&samples).unwrap(), 0);
    assert_eq!(l.events(0).unwrap(), journal);
    // A stale fixture row that shares the live session is still ignored.
    assert_eq!(l.replay_observations(&[observation(0, 0)]).unwrap(), 0);
    assert!(l.get(active.id).unwrap().playing);
    assert_eq!(l.events(0).unwrap(), journal);
}

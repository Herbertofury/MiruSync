use miru_core::{Library, MediaKind, Observation, Playback, identify};

#[test]
fn compact_fansub_groups_and_versions_find_the_existing_absolute_episode() {
    let library = Library::memory().unwrap();
    let expected = library.add("黄昏の街 E123").unwrap();
    for raw in [
        r"C:\media\[Fansub]黄昏の街 - 0123v2[1080p][DEADBEEF].mkv",
        "[Studio][黄昏の街][123][1080p].mp4",
        "[Team] 黄昏の街 [0123V3] [HEVC].mkv",
        "黄昏の街 - [123v2].mkv",
        "黄昏の街 第123話.mkv",
    ] {
        let item = library.add(raw).unwrap();
        assert_eq!(item.id, expected.id, "{raw}: {item:?}");
        assert_eq!(item.kind, MediaKind::Anime);
        assert_eq!(item.season, None);
    }
    assert_eq!(library.list().unwrap().len(), 1);
}

#[test]
fn seasonal_fansub_markers_do_not_collapse_into_absolute_or_other_seasons() {
    let library = Library::memory().unwrap();
    let absolute = library.add("Moon Ferry E07").unwrap();
    let first = library.add("Moon Ferry S01E07").unwrap();
    let second = library.add("Moon Ferry S02E07").unwrap();
    assert_ne!(absolute.id, first.id);
    assert_ne!(first.id, second.id);
    for raw in [
        "[Team] Moon Ferry S2 - 07v2 [1080p].mkv",
        "Moon Ferry Season 2 - 07.mkv",
        "Moon Ferry 2nd Season - 07.mkv",
        "[Team]Moon Ferry[S02][07v2].mkv",
        "Moon Ferry 第2期 第07話.mkv",
    ] {
        let parsed = identify(raw).unwrap();
        assert_eq!(parsed.kind, MediaKind::Anime, "{raw}");
        assert_eq!(library.add(raw).unwrap().id, second.id, "{raw}: {parsed:?}");
    }
    assert_eq!(library.list().unwrap().len(), 3);
}

#[test]
fn revisions_keep_both_edges_of_ranges_and_never_merge_a_single_episode() {
    let library = Library::memory().unwrap();
    let single = library.add("Moon Ferry E07").unwrap();
    for raw in [
        "[Team] Moon Ferry - 07v2-08v3 [720p].mkv",
        "[Team] Moon Ferry [07v2-08v3].mkv",
        "Moon Ferry S01E07v2-E08v3.mkv",
        "Moon Ferry 第07話～第08話.mkv",
        "Moon Ferry 第07-08話.mkv",
    ] {
        let item = library.add(raw).unwrap();
        assert_eq!(
            (item.episode, item.episode_end),
            (Some(7), Some(8)),
            "{raw}"
        );
        assert_ne!(item.id, single.id);
    }
    assert_eq!(library.list().unwrap().len(), 3);
    for raw in [
        "Moon Ferry - 08v2-07v3.mkv",
        "[Team] Moon Ferry [07v2-07v3].mkv",
    ] {
        assert!(identify(raw).is_err(), "{raw}");
    }
}

#[test]
fn ambiguous_numbers_years_and_specials_do_not_become_regular_episodes() {
    for raw in [
        "Moon Ferry 2.mkv",
        "Moon Ferry [07].mkv",
        "[Team] Moon Ferry [1080].mkv",
        "[Team] Moon Ferry [OVA 07.5].mkv",
        "Moon Ferry - 07.5.mkv",
        "Moon Ferry S2E07.5.mkv",
        "Moon Ferry - 07.5v2 [1080p].mkv",
    ] {
        assert_eq!(identify(raw).unwrap().episode, None, "{raw}");
    }
    for raw in [
        "Moon Ferry - 2024.mkv",
        "[Team] Moon Ferry [2024][1080p].mkv",
        "Moon Ferry (2024).mp4",
    ] {
        let film = identify(raw).unwrap();
        assert_eq!(
            (&*film.title, film.year, film.kind, film.episode),
            ("Moon Ferry", Some(2024), MediaKind::Movie, None),
            "{raw}"
        );
    }
    for raw in [
        "Moon Ferry [OVA 07v2].mkv",
        "[Group]Moon Ferry [SP07].mkv",
        "Moon Ferry OAD 7",
    ] {
        let item = identify(raw).unwrap();
        assert_eq!(
            (&*item.title, item.season, item.episode, item.kind),
            ("Moon Ferry", Some(0), Some(7), MediaKind::Anime),
            "{raw}"
        );
    }
    assert_eq!(identify("Moon Ferry E2024").unwrap().episode, Some(2024));
    assert_eq!(
        identify("[Team] Moon Ferry S02E07.mkv").unwrap().kind,
        MediaKind::Television
    );
}

#[test]
fn live_filenames_reuse_manual_aliases_and_cannot_escape_exclusions() {
    let library = Library::memory().unwrap();
    let expected = library.add("Evening E07").unwrap();
    library.add_alias(expected.id, "黄昏 E07").unwrap();
    let mut capture = Observation {
        title: "[Group]黄昏[07v2][1080p].mkv".into(),
        source: "fixture".into(),
        session: "anime".into(),
        state: Playback::Playing,
        duration_ms: 20_000,
        ..Default::default()
    };
    library.set_entry_ignored(expected.id, true).unwrap();
    assert!(library.observe(&capture).unwrap().is_none());
    assert!(library.events(0).unwrap().is_empty());
    library.set_entry_ignored(expected.id, false).unwrap();
    assert_eq!(library.observe(&capture).unwrap().unwrap().id, expected.id);
    capture.at_ms = 1_000;
    capture.title = "黄昏 第07話.mkv".into();
    capture.position_ms = 1_000;
    let same = library.observe(&capture).unwrap().unwrap();
    assert_eq!((same.id, same.viewed_ms), (expected.id, 1_000));
    assert_eq!(library.list().unwrap().len(), 1);
}

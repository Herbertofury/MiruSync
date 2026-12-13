use miru_core::{Action, Error, Library, MediaKind, Observation, Playback};

fn sample(title: &str, with_series: bool, position_ms: u64) -> Observation {
    Observation {
        source: "synthetic-player".into(),
        session: "season-change".into(),
        title: title.into(),
        series: with_series.then(|| "Moon Ferry".into()),
        season: Some(2),
        episode: Some(7),
        kind: MediaKind::Anime,
        state: Playback::Playing,
        duration_ms: 10_000,
        at_ms: position_ms as i64,
        position_ms,
        ..Default::default()
    }
}

#[test]
fn structured_episode_does_not_inherit_a_stale_seasons_range() {
    for with_series in [false, true] {
        let library = Library::memory().unwrap();
        let single = library.add("Moon Ferry S02E07").unwrap();
        let pair = library.add("Moon Ferry S02E07-E08").unwrap();
        for position in [0, 5_000] {
            let capture = sample("Moon Ferry S1 - 07v2-08v3.mkv", with_series, position);
            let row = library.observe(&capture).unwrap().unwrap();
            assert_eq!(row.id, single.id, "wrong entry: {row:?}");
            assert_eq!(row.episode_end, None);
        }
        assert!(library.get(single.id).unwrap().watched);
        assert_eq!(library.get(pair.id).unwrap(), pair);
        let events = library.events(0).unwrap();
        assert_eq!(events.len(), 2);
        assert!(events.iter().all(|e| e.media_id == single.id));
        assert_eq!(events[1].action, Action::Watched);
    }
}

#[test]
fn stale_range_cannot_bypass_an_ignored_episode() {
    for with_series in [false, true] {
        let library = Library::memory().unwrap();
        library
            .set_title_ignored("Moon Ferry S02E07", true)
            .unwrap();
        let capture = sample("Moon Ferry S01E07-E08", with_series, 0);
        assert!(library.observe(&capture).unwrap().is_none());
        assert!(library.list().unwrap().is_empty());
        assert!(library.events(0).unwrap().is_empty());
    }
}

#[test]
fn a_season_conflict_without_an_explicit_episode_breaks_continuity() {
    for with_series in [false, true] {
        for stale in ["Moon Ferry 第1期 第07話", "Moon Ferry OVA 07"] {
            let library = Library::memory().unwrap();
            let mut current = sample("Moon Ferry S02E07", with_series, 0);
            current.episode = None;
            let id = library.observe(&current).unwrap().unwrap().id;
            let mut delayed = sample(stale, with_series, 2_500);
            delayed.episode = None;
            assert!(
                matches!(library.observe(&delayed), Err(Error::Invalid(_))),
                "{stale}, series={with_series}"
            );
            assert!(!library.get(id).unwrap().playing);
            current.at_ms = 5_000;
            current.position_ms = 5_000;
            let resumed = library.observe(&current).unwrap().unwrap();
            assert_eq!(
                (resumed.id, resumed.viewed_ms, resumed.watched),
                (id, 0, false)
            );
            assert_eq!(library.list().unwrap().len(), 1);
            assert_eq!(library.events(0).unwrap().len(), 1);
        }
    }
}

#[test]
fn compatible_numbering_preserves_range_and_specials() {
    for with_series in [false, true] {
        for (title, metadata_season, expected_season, end) in [
            ("Moon Ferry S02E07-E08", Some(2), Some(2), Some(8)),
            ("Moon Ferry S02E07-E08", None, Some(2), Some(8)),
            ("Moon Ferry E07-E08", None, None, Some(8)),
            ("Moon Ferry OVA 07", Some(0), Some(0), None),
        ] {
            let library = Library::memory().unwrap();
            let mut capture = sample(title, with_series, 0);
            capture.season = metadata_season;
            let row = library.observe(&capture).unwrap().unwrap();
            assert_eq!(
                (row.season, row.episode, row.episode_end),
                (expected_season, Some(7), end),
                "{title}"
            );
        }
    }
}

#[test]
fn season_conflict_in_a_replay_rejects_the_batch_before_false_completion() {
    let library = Library::memory().unwrap();
    let first = sample("Moon Ferry S02E07", false, 0);
    let mut delayed = sample("Moon Ferry S01E07", false, 5_000);
    delayed.episode = None;
    assert!(matches!(
        library.replay_observations(&[first, delayed]),
        Err(Error::BatchObservation { index: 1, source }) if matches!(*source, Error::Invalid(_))
    ));
    assert!(library.events(0).unwrap().is_empty());
    assert!(library.list().unwrap().is_empty());
}

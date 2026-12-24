use miru_calendar::{
    Audience, Calendar, Confidence, Edition, Error, Filter, Interest, Kind, Provider, Quarter,
    ReminderPolicy, Report, Snapshot, TimeZone, Timestamp, When, simkl,
};
use std::num::NonZeroU64;

fn snapshot() -> Snapshot {
    Snapshot::from_json(include_bytes!("../fixtures/releases.json")).unwrap()
}
fn calendar(reports: Vec<Report>) -> Calendar {
    Calendar::new(Snapshot {
        reports,
        ..Default::default()
    })
    .unwrap()
}
fn instant(s: &str) -> Timestamp {
    s.parse().unwrap()
}
fn num(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

#[test]
fn strong_links_cross_titles_and_propagate_interest_across_episodes() {
    let c = Calendar::new(snapshot()).unwrap();
    assert_eq!(c.releases().len(), 4);
    let filter = Filter {
        audience: Audience::Watching,
        ..Default::default()
    };
    let a = c.agenda("America/Denver", &filter).unwrap();
    assert_eq!(a.items().len(), 2);
    let first = a.items()[0].release;
    assert_eq!(first.reports().len(), 2);
    assert_eq!(first.preferred().source, Provider::Anilist);
    assert!(first.interests().contains(&Interest::Watching));
    assert_eq!(
        first.preferred().when.reported(),
        "2027-03-14T18:00:00+09:00"
    );
    assert_eq!(
        first.preferred().when.instant(),
        Some(instant("2027-03-14T09:00:00Z"))
    );
    assert!(!first.conflict());
    let found = c
        .agenda(
            "UTC",
            &Filter {
                source: Some(Provider::Simkl),
                confirmed_only: true,
                search: "NORTHBOUND".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(found.items().len(), 1);
    assert_eq!(found.items()[0].release.uid(), first.uid());
    let movies = c
        .agenda(
            "UTC",
            &Filter {
                audience: Audience::Watchlist,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(movies.items().len(), 1);
    assert_eq!(movies.items()[0].release.preferred().kind, Kind::Movie);
}

#[test]
fn same_name_and_numbers_do_not_join_different_editions_or_numbering() {
    let mut r = snapshot().reports.remove(0);
    r.links.clear();
    let mut rows = vec![r.clone()];
    rows.push(Report {
        source: Provider::Anilist,
        ..r.clone()
    });
    rows.push(Report {
        id: num(9999),
        ..r.clone()
    });
    rows.push(Report {
        edition: Edition::Dubbed,
        ..r.clone()
    });
    rows.push(Report {
        region: Some("GB".into()),
        ..r.clone()
    });
    rows.push(Report {
        episode: None,
        kind: Kind::Movie,
        ..r.clone()
    });
    for season in [0, 1] {
        let mut seasonal = r.clone();
        seasonal.episode.as_mut().unwrap().season = Some(season);
        rows.push(seasonal);
    }
    let unique = rows.len();
    rows.extend(rows.clone());
    let c = calendar(rows);
    assert_eq!(c.releases().len(), unique);
    assert!(c.releases().iter().all(|r| r.reports().len() == 1));
}

#[test]
fn bridge_links_are_transitive_and_conflicts_do_not_replace_the_last_good_snapshot() {
    let mut s = snapshot();
    let mal = Report {
        source: Provider::Mal,
        id: num(9),
        links: [(Provider::Anilist, num(20001))].into(),
        ..s.reports[0].clone()
    };
    s.reports.push(mal.clone());
    let mut c = Calendar::new(s).unwrap();
    assert!(c.releases().iter().any(|r| r.reports().len() == 3));
    let before = serde_json::to_vec(c.snapshot()).unwrap();
    let conflict = Report {
        id: num(10),
        ..mal.clone()
    };
    assert!(matches!(
        c.replace_feed(Provider::Mal, Kind::Anime, vec![mal.clone(), conflict]),
        Err(Error::ConflictingIds)
    ));
    assert!(
        c.replace_feed(Provider::Simkl, Kind::Movie, vec![mal])
            .is_err()
    );
    assert_eq!(before, serde_json::to_vec(c.snapshot()).unwrap());
}

#[test]
fn uid_survives_schedule_changes_and_order_does_not_pick_the_winner() {
    let mut a = snapshot();
    a.reports.truncate(2);
    a.reports[0].confidence = Confidence::Confirmed;
    a.reports[0].when = "2027-03-15T09:00:00Z".parse().unwrap();
    let mut b = a.clone();
    b.reports.reverse();
    let mut c = Calendar::new(a).unwrap();
    let other = Calendar::new(b).unwrap();
    assert_eq!(c.releases()[0].preferred(), other.releases()[0].preferred());
    let original = c.releases()[0].uid().to_string();
    assert!(c.releases()[0].conflict());
    assert!(
        c.agenda(
            "UTC",
            &Filter {
                confirmed_only: true,
                ..Default::default()
            }
        )
        .unwrap()
        .items()
        .is_empty()
    );
    let policy = ReminderPolicy::new(15).unwrap();
    let agenda = c.agenda("UTC", &Filter::default()).unwrap();
    assert!(
        agenda
            .reminders(instant("2026-01-01T00:00:00Z"), policy)
            .is_empty()
    );
    let mut update = c.snapshot().reports[0].clone();
    update.when = "2027-03-14T09:00:00Z".parse().unwrap();
    update.title = "Corrected name".into();
    c.replace_feed(Provider::Simkl, Kind::Anime, vec![update])
        .unwrap();
    assert!(!c.releases()[0].conflict());
    assert_eq!(c.releases()[0].uid(), original);
    assert_eq!(c.releases()[0].interests().len(), 1);
}

#[test]
fn date_only_days_never_drift_and_exact_instants_use_real_zones() {
    let c = Calendar::new(snapshot()).unwrap();
    for zone in [
        "UTC",
        "Pacific/Kiritimati",
        "America/Denver",
        "Asia/Tokyo",
        "Pacific/Honolulu",
    ] {
        let f = Filter {
            kind: Some(Kind::Movie),
            ..Default::default()
        };
        let a = c.agenda(zone, &f).unwrap();
        let movie = &a.items()[0];
        assert_eq!(movie.day.to_string(), "2027-03-14");
        assert!(movie.local.is_none());
    }
    let day = "2027-03-14".parse().unwrap();
    let filter = Filter {
        from: Some(day),
        through: Some(day),
        ..Default::default()
    };
    let a = c.agenda("America/Denver", &filter).unwrap();
    assert_eq!(a.items().len(), 3);
    assert_eq!(a.items()[1].local.as_ref().unwrap().hour(), 3);
    assert_eq!(a.items()[2].local.as_ref().unwrap().hour(), 18);
    assert_eq!(c.agenda("UTC", &filter).unwrap().items().len(), 2);
    assert!(c.agenda("Mars/Olympus", &filter).is_err());
    assert!(
        c.agenda(
            "UTC",
            &Filter {
                from: Some("2028-01-01".parse().unwrap()),
                ..filter
            }
        )
        .is_err()
    );
}

#[test]
fn season_browsing_uses_local_quarter_without_assuming_a_series_premiere() {
    let mut report = snapshot().reports.remove(0);
    report.when = "2027-04-01T01:00:00Z".parse().unwrap();
    let c = calendar(vec![report]);
    let f = Filter {
        anime_quarter: Some((2027, Quarter::Winter)),
        ..Default::default()
    };
    assert_eq!(c.agenda("America/Denver", &f).unwrap().items().len(), 1);
    assert_eq!(c.agenda("Asia/Tokyo", &f).unwrap().items().len(), 0);
}

#[test]
fn invalid_times_dates_or_identifiers_fail_closed() {
    for s in [
        "2027-02-29",
        "2027-04-31",
        "2027-04-01T00:00:00",
        "2027-01-01 01:01:01Z",
        "2027-04-01T00:00:60Z",
        "2027-01-01T00:00:00.333Z",
        "2027-01-01T00:00:00+25:01",
        "not a date",
        "",
    ] {
        assert!(s.parse::<When>().is_err(), "{s}");
    }
    let valid: When = "2028-02-29T06:00:00.000-07:00".parse().unwrap();
    assert_eq!(valid.day_in(&TimeZone::UTC).to_string(), "2028-02-29");
    let bad = include_str!("../fixtures/releases.json").replace("10001", "0");
    assert!(Snapshot::from_json(bad.as_bytes()).is_err());
}

#[test]
fn every_release_in_a_large_fixture_is_returned() {
    let base = snapshot().reports.pop().unwrap();
    let rows = (1..=5001)
        .map(|n| Report {
            id: num(n),
            ..base.clone()
        })
        .collect();
    let c = calendar(rows);
    let a = c.agenda("UTC", &Filter::default()).unwrap();
    assert_eq!(a.items().len(), 5001);
}

#[test]
fn simkl_file_joins_by_string_key_and_preserves_the_dst_fold() {
    let rows = simkl::parse_v2(
        Kind::Television,
        include_bytes!("../fixtures/simkl-tv.json"),
    )
    .unwrap();
    assert_eq!(rows[0].links[&Provider::Tmdb], num(40001));
    assert_eq!(rows[0].links[&Provider::Tvdb], num(50001));
    assert_eq!(rows[0].confidence, Confidence::Reported);
    let c = calendar(rows);
    let a = c.agenda("America/Denver", &Filter::default()).unwrap();
    let times = a
        .items()
        .iter()
        .map(|v| {
            v.local
                .as_ref()
                .unwrap()
                .strftime("%Y-%m-%dT%H:%M%:z")
                .to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(times, ["2027-11-07T01:30-06:00", "2027-11-07T01:30-07:00"]);
}

#[test]
fn anime_absolute_special_and_movie_records_use_the_right_date() {
    let fixture = br#"{"calendar":[
        {"simkl_id":10,"date":"2027-06-01T01:00:00Z","episode":{"episode":6}},
        {"simkl_id":10,"date":"2027-06-02T02:00:00Z","episode":{"season":0,"episode":6}},
        {"simkl_id":11,"date":"2027-06-03T03:00:00Z"}
    ],"metadata":{
        "10":{"title":"Test","anime_type":"tv","ids":{"simkl_id":10,"anilist":21,"tmdb":"5"}},
        "11":{"title":"Test movie","anime_type":"movie","ids":{"simkl_id":11}}
    }}"#;
    let rows = simkl::parse_v2(Kind::Anime, fixture).unwrap();
    assert_eq!(rows[0].episode.unwrap().season, None);
    assert_eq!(rows[1].episode.unwrap().season, Some(0));
    assert!(rows[2].episode.is_none());
    assert_eq!(rows[0].links[&Provider::Anilist], num(21));
    assert!(!rows[0].links.contains_key(&Provider::Tmdb));
    assert_eq!(calendar(rows).releases().len(), 3);
    let film=br#"{"calendar":[{"simkl_id":9,"date":"2027-05-30T04:00:00Z"}],"metadata":{"9":{"title":"Test","ids":{"simkl_id":9},"release_date":"2025-01-01T01:00:00Z","dvd_date":"06/03/2027"}}}"#;
    let movies = simkl::parse_v2(Kind::Movie, film).unwrap();
    assert_eq!(movies[0].when.reported(), "2027-05-30T04:00:00Z");
}

#[test]
fn orphan_metadata_ambiguous_seasons_and_wrong_feed_shapes_are_rejected() {
    let text = include_str!("../fixtures/simkl-tv.json");
    for (from, to) in [
        (r#""30001":"#, r#""404":"#),
        (r#""simkl_id":30001,"tmdb""#, r#""simkl_id":30002,"tmdb""#),
        (r#""season":2,"#, ""),
        (r#""episode":1,"#, r#""episode":0,"#),
        ("07:30:00Z", "07:30:00"),
    ] {
        let bad = text.replace(from, to);
        assert_ne!(text, bad);
        assert!(
            simkl::parse_v2(Kind::Television, bad.as_bytes()).is_err(),
            "{from}"
        );
    }
    assert!(simkl::parse_v2(Kind::Movie, text.as_bytes()).is_err());
}

#[test]
fn duplicate_decoded_metadata_keys_do_not_choose_a_surviving_identity() {
    let clean = r#"{"calendar":[{"simkl_id":10,"date":"2027-06-01T01:00:00Z"}],"metadata":{"10":{"title":"Fixture","ids":{"simkl_id":10,"tmdb":21}}}}"#;
    let rows = simkl::parse_v2(Kind::Movie, clean.as_bytes()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Fixture");
    assert_eq!(rows[0].links[&Provider::Tmdb], num(21));

    let record = r#""10":{"title":"Fixture","ids":{"simkl_id":10,"tmdb":21}}"#;
    for key in ["10", r#"\u0031\u0030"#] {
        for (title, id) in [("Fixture", 21), ("Contradictory title", 99)] {
            let extra = format!(
                r#""{key}":{{"title":"{title}","ids":{{"simkl_id":10,"tmdb":{id}}}}}"#
            );
            for pair in [format!("{record},{extra}"), format!("{extra},{record}")] {
                let duplicate = clean.replace(record, &pair);
                assert_ne!(duplicate, clean);
                assert!(matches!(
                    simkl::parse_v2(Kind::Movie, duplicate.as_bytes()),
                    Err(Error::Json { .. })
                ));
            }
        }
    }
}

#[test]
fn returning_filter_never_invents_a_season_for_absolute_numbering() {
    let c = Calendar::new(snapshot()).unwrap();
    let agenda = c
        .agenda(
            "UTC",
            &Filter {
                returning_only: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(agenda.items().len(), 1);
    assert_eq!(
        agenda.items()[0].release.preferred().label(),
        "A Sea of Signals S03E01"
    );
}

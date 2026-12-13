use super::*;
use serde_json::json;

const OLD: &str = "2026-05-07T14:10:00.125Z";
const NEW: &str = "2026-05-08T00:11:22Z";
const ACCOUNT: i64 = 42;

fn activities(all: Option<&str>) -> Value {
    let tv = json!({
        "all":all,"rated_at":null,"playback":null,"plantowatch":null,
        "completed":all,"dropped":null,"removed_from_list":null,
        "watching":null,"hold":null
    });
    let mut movies = tv.clone();
    let fields = movies.as_object_mut().unwrap();
    fields.remove("watching");
    fields.remove("hold");
    json!({"all":all,"tv_shows":tv,"movies":movies,"anime":tv,
        "settings":{"all":null},"custom_lists":{"lists":{"all":null}}})
}

fn single(catalog: Catalog, id: i64) -> Value {
    let wrapper = if catalog == Catalog::Movies {
        "movie"
    } else {
        "show"
    };
    json!({(catalog.name()):[{
        (wrapper):{"title":"Example","year":2025,"ids":{"simkl":id}},
        "status":"completed","watched_episodes_count":7
    }]})
}

fn step(batch: Batch<'_>, expected: Read, value: Value) -> Batch<'_> {
    let ticket = batch.next_read().unwrap();
    assert_eq!(*ticket.read(), expected);
    batch.accept(ACCOUNT, &ticket, 200, &value).unwrap()
}

fn baseline(library: &Library) -> Preview {
    let mut preview = Preview::new(library, ACCOUNT).unwrap();
    let mut batch = preview
        .begin(library, ACCOUNT, &activities(Some(OLD)))
        .unwrap();
    for catalog in TYPES {
        batch = step(batch, Read::Baseline(catalog), single(catalog, 11));
    }
    batch.finish().unwrap();
    preview
}

#[test]
fn baseline_isolated_by_catalog_account_and_library_does_not_create_local_events() {
    let library = Library::memory().unwrap();
    let other = Library::memory().unwrap();
    let mut view = baseline(&library);
    assert!(library.events(0).unwrap().is_empty());
    assert_eq!(view.items().len(), 3);
    assert_eq!(view.account(), ACCOUNT);
    assert_eq!(view.cursor(), Some(OLD));
    assert!(
        view.items()
            .values()
            .all(|i| i.status == "completed" && i.reported_episodes == Some(7))
    );
    let anchor = activities(Some(OLD));
    assert!(matches!(
        view.begin(&other, ACCOUNT, &anchor),
        Err(ImportError::Scope)
    ));
    assert!(matches!(
        view.begin(&library, 77, &anchor),
        Err(ImportError::Scope)
    ));
    assert!(matches!(Preview::new(&library, 0), Err(ImportError::Scope)));
    let idle = view.begin(&library, ACCOUNT, &anchor).unwrap();
    assert!(idle.next_read().is_none());
    idle.finish().unwrap();
    assert_eq!(view.items().len(), 3);
}

#[test]
fn interruption_error_wrong_account_and_replayed_responses_keep_entire_old_snapshot() {
    let library = Library::memory().unwrap();
    let mut view = Preview::new(&library, ACCOUNT).unwrap();
    let anchor = activities(Some(OLD));
    let batch = view.begin(&library, ACCOUNT, &anchor).unwrap();
    let stale = batch.next_read().unwrap();
    let batch = step(
        batch,
        Read::Baseline(Catalog::Shows),
        single(Catalog::Shows, 1),
    );
    assert_eq!(batch.finish(), Err(ImportError::Incomplete));
    let batch = view.begin(&library, ACCOUNT, &anchor).unwrap();
    assert!(matches!(
        batch.accept(ACCOUNT, &stale, 200, &json!({})),
        Err(ImportError::Stale)
    ));
    let batch = view.begin(&library, ACCOUNT, &anchor).unwrap();
    let ticket = batch.next_read().unwrap();
    assert!(matches!(
        batch.accept(1, &ticket, 200, &json!({})),
        Err(ImportError::Scope)
    ));
    assert!(!view.has_baseline());
    assert!(view.items().is_empty());

    let mut view = baseline(&library);
    let mut changed = activities(Some(NEW));
    changed["anime"]["removed_from_list"] = json!(NEW);
    let batch = view.begin(&library, ACCOUNT, &changed).unwrap();
    let batch = step(
        batch,
        Read::Delta {
            date_from: OLD.into(),
        },
        single(Catalog::Shows, 99),
    );
    let ticket = batch.next_read().unwrap();
    assert!(matches!(
        batch.accept(ACCOUNT, &ticket, 429, &json!({})),
        Err(ImportError::Response)
    ));
    assert_eq!(view.cursor(), Some(OLD));
    assert_eq!(view.items().len(), 3);
    assert!(view.possible_removals().is_empty());
}

#[test]
fn delta_uses_previous_exact_all_and_audits_never_delete_or_guess_details() {
    let library = Library::memory().unwrap();
    let mut view = baseline(&library);
    let mut next = activities(Some(OLD));
    next["all"] = json!(NEW);
    next["tv_shows"]["all"] = json!(NEW);
    next["tv_shows"]["watching"] = json!(NEW);
    next["anime"]["all"] = json!(NEW);
    next["anime"]["removed_from_list"] = json!(NEW);
    let batch = view.begin(&library, ACCOUNT, &next).unwrap();
    next["all"] = json!("changed after beginning"); // cannot move the anchor
    let batch = step(
        batch,
        Read::Delta {
            date_from: OLD.into(),
        },
        single(Catalog::Shows, 12),
    );
    let batch = step(
        batch,
        Read::AuditIds(Catalog::Anime),
        json!({"anime":[{"show":{"ids":{"simkl":77}}}]}),
    );
    assert!(batch.next_read().is_none());
    batch.finish().unwrap();
    let missing = Key {
        catalog: Catalog::Anime,
        simkl_id: 11,
    };
    let unknown = Key {
        catalog: Catalog::Anime,
        simkl_id: 77,
    };
    assert!(view.items().contains_key(&missing));
    assert!(!view.items().contains_key(&unknown));
    assert_eq!(view.items().len(), 4);
    assert_eq!(view.possible_removals(), &BTreeSet::from([missing]));
    assert_eq!(view.missing_details(), &BTreeSet::from([unknown]));
    assert_eq!(view.cursor(), Some(NEW));
    assert!(library.events(0).unwrap().is_empty());
    assert!(matches!(
        view.begin(&library, ACCOUNT, &activities(Some(OLD))),
        Err(ImportError::Cursor)
    ));
}

#[test]
fn only_list_changes_trigger_deltas_and_unexpected_shapes_do_not_advance() {
    let library = Library::memory().unwrap();
    let mut view = baseline(&library);
    let mut v = activities(Some(OLD));
    for domain in ["settings", "custom", "rated_at", "playback"] {
        let mut trial = baseline(&library);
        let mut next = v.clone();
        next["all"] = json!(NEW);
        match domain {
            "settings" => next["settings"]["all"] = json!(NEW),
            "custom" => next["custom_lists"]["lists"]["all"] = json!(NEW),
            bucket => {
                next["movies"]["all"] = json!(NEW);
                next["movies"][bucket] = json!(NEW);
            }
        }
        let batch = trial.begin(&library, ACCOUNT, &next).unwrap();
        assert!(batch.next_read().is_none());
        batch.finish().unwrap();
        assert_eq!(trial.cursor(), Some(NEW));
    }
    v["movies"]["hold"] = json!(NEW);
    v["tv_shows"]["completed"] = json!("not a timestamp");
    assert!(matches!(
        view.begin(&library, ACCOUNT, &v),
        Err(ImportError::Shape)
    ));
    let mut duplicate = single(Catalog::Movies, 1);
    let row = duplicate["movies"][0].clone();
    duplicate["movies"].as_array_mut().unwrap().push(row);
    let mut invalid = single(Catalog::Movies, 1);
    invalid["movies"][0]["status"] = json!("watching");
    for bad in [
        json!(null),
        json!({"error":"max_items"}),
        duplicate,
        invalid,
        json!({"anime":[{"anime":{"title":"A","ids":{"simkl":1}},"show":{"title":"B","ids":{"simkl":2}},"status":"completed"}]}),
        single(Catalog::Movies, 0),
    ] {
        let batch = view
            .begin(&library, ACCOUNT, &activities(Some(NEW)))
            .unwrap();
        let ticket = batch.next_read().unwrap();
        assert!(matches!(
            batch.accept(ACCOUNT, &ticket, 200, &bad),
            Err(ImportError::Shape)
        ));
        assert_eq!(view.cursor(), Some(OLD));
    }
}

#[test]
fn null_watermark_is_distinct_from_no_baseline_and_never_becomes_a_fake_date() {
    let library = Library::memory().unwrap();
    let mut view = Preview::new(&library, ACCOUNT).unwrap();
    let fresh = activities(None);
    let mut initial = view.begin(&library, ACCOUNT, &fresh).unwrap();
    for catalog in TYPES {
        initial = step(initial, Read::Baseline(catalog), json!({}));
    }
    initial.finish().unwrap();
    assert!(view.has_baseline());
    assert_eq!(view.cursor(), None);
    assert!(
        view.begin(&library, ACCOUNT, &fresh)
            .unwrap()
            .next_read()
            .is_none()
    );
    let batch = view
        .begin(&library, ACCOUNT, &activities(Some(NEW)))
        .unwrap();
    assert_eq!(
        batch.next_read().unwrap().read(),
        &Read::Baseline(Catalog::Shows)
    );
}

#[test]
fn oversized_incomplete_and_misdirected_inputs_keep_the_last_checkpoint() {
    let library = Library::memory().unwrap();
    let mut view = baseline(&library);
    let anchor = activities(Some(NEW));
    let batch = view.begin(&library, ACCOUNT, &anchor).unwrap();
    let ticket = batch.next_read().unwrap();
    assert!(matches!(
        batch.accept(ACCOUNT, &ticket, 400, &json!({"error":"max_items"})),
        Err(ImportError::SplitRequired)
    ));
    assert_eq!(view.cursor(), Some(OLD));
    let mut same_second = activities(Some(OLD));
    same_second["anime"]["watching"] = json!(OLD);
    assert!(matches!(
        view.begin(&library, ACCOUNT, &same_second),
        Err(ImportError::Cursor)
    ));
    let mut empty = Preview::new(&library, ACCOUNT).unwrap();
    let batch = empty.begin(&library, ACCOUNT, &anchor).unwrap();
    let ticket = batch.next_read().unwrap();
    assert!(matches!(
        batch.accept(ACCOUNT, &ticket, 200, &single(Catalog::Anime, 1)),
        Err(ImportError::Shape)
    ));
    assert!(!empty.has_baseline());
}

#[test]
fn replacement_evidence_clears_review_flag_without_replaying_a_watch() {
    let library = Library::memory().unwrap();
    let mut view = baseline(&library);
    let mut next = activities(Some(OLD));
    next["all"] = json!(NEW);
    next["movies"]["all"] = json!(NEW);
    next["movies"]["removed_from_list"] = json!(NEW);
    let batch = view.begin(&library, ACCOUNT, &next).unwrap();
    step(batch, Read::AuditIds(Catalog::Movies), json!({}))
        .finish()
        .unwrap();
    assert_eq!(view.possible_removals().len(), 1);
    assert_eq!(view.items().len(), 3);
    let newer = "2026-05-08T00:12:00Z";
    next["all"] = json!(newer);
    next["movies"]["all"] = json!(newer);
    next["movies"]["plantowatch"] = json!(newer);
    let batch = view.begin(&library, ACCOUNT, &next).unwrap();
    let mut row = single(Catalog::Movies, 11);
    row["movies"][0]["status"] = json!("plantowatch");
    step(
        batch,
        Read::Delta {
            date_from: NEW.to_owned(),
        },
        row,
    )
    .finish()
    .unwrap();
    assert!(view.possible_removals().is_empty());
    assert_eq!(view.items().len(), 3);
    let key = Key {
        catalog: Catalog::Movies,
        simkl_id: 11,
    };
    assert_eq!(view.items()[&key].status, "plantowatch");
    assert!(library.events(0).unwrap().is_empty());
}

#[test]
fn accepts_official_native_anime_rows_and_keeps_cours_separate() {
    let library = Library::memory().unwrap();
    let mut preview = baseline(&library);
    let batch = preview
        .begin(&library, ACCOUNT, &activities(Some(NEW)))
        .unwrap();
    step(
        batch,
        Read::Delta { date_from: OLD.to_owned() },
        json!({"anime":[
            {"anime":{"title":"Example Part 1","ids":{"simkl":40,"tmdb":"100"}},"status":"completed","watched_episodes_count":12},
            {"anime":{"title":"Example Part 2","ids":{"simkl":41,"tmdb":"100"}},"status":"watching","watched_episodes_count":1}
        ]}),
    ).finish().unwrap();
    for (id, title, count) in [(40, "Example Part 1", 12), (41, "Example Part 2", 1)] {
        let item = &preview.items()[&Key {
            catalog: Catalog::Anime,
            simkl_id: id,
        }];
        assert_eq!((&*item.title, item.reported_episodes), (title, Some(count)));
    }
    assert_eq!(preview.cursor(), Some(NEW));
    assert!(library.events(0).unwrap().is_empty());
}

use super::*;
use miru_core::{Library, MediaKind, Observation, Playback};
use model::{parse_clock, remaining_ms};

#[test]
fn accepts_explicit_path_without_touching_default() {
    assert_eq!(
        parse_args(["--db".into(), "A B.sqlite3".into()]),
        Ok(Launch::Library(Some("A B.sqlite3".into())))
    );
    assert!(parse_args(["--db".into()]).is_err());
    assert!(parse_args(["--db".into(), "db".into(), "extra".into()]).is_err());
    assert_eq!(parse_args(["-h".into()]), Ok(Launch::Help));
}

#[test]
fn bookmark_parser_preserves_long_durations_and_rejects_overflow() {
    for n in [0, 1, 59, 3600, 86401, 999_999_999] {
        assert_eq!(parse_clock(&clock(n * 1000)), Ok(n * 1000));
    }
    assert_eq!(parse_clock("90:00"), Ok(5400000));
    for s in [
        "",
        "1",
        "2:99",
        "1:2",
        "-2:15",
        "0:60:02",
        "1:2:3:4",
        "18446744073709551615:39",
    ] {
        assert!(parse_clock(s).is_err());
    }
}

#[test]
fn local_library_reopens_with_corrected_identity_bookmark_and_preferences() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("test.sqlite");
    let mut m = Model::open(&db).unwrap();
    m.save(Edit::Add, "[Studio] Northern.Lights.S01E03.1080p.mkv")
        .unwrap();
    let id = m.selected.unwrap();
    assert_eq!(m.selected().unwrap().episode, Some(3));
    m.save(Edit::Position(id), "17:45").unwrap();
    m.save(Edit::Rename(id), "Northern Lights S01E04").unwrap();
    m.set_favorite(id, true).unwrap();
    m.set_watched(id, true).unwrap();
    m.set_watched(id, false).unwrap();
    m.save(Edit::Threshold, "65").unwrap();
    assert!(m.save(Edit::Threshold, "101").is_err());
    m.toggle_pause().unwrap();
    drop(m);
    let mut m = Model::open(&db).unwrap();
    let item = m.selected().unwrap();
    assert_eq!(item.id, id);
    assert_eq!(item.episode, Some(4));
    assert_eq!(item.kind, MediaKind::Television);
    assert_eq!(item.position_ms, 1_065_000);
    assert_eq!(item.viewed_ms, 0);
    assert!(item.favorite && !item.watched && m.data.paused);
    assert_eq!(m.data.threshold, 65);
    m.filter = Filter::Favorites;
    m.query = "s01e04".to_string();
    m.refilter();
    assert_eq!(m.visible.len(), 1);
    m.filter = Filter::Watched;
    m.refilter();
    assert!(m.visible.is_empty());
}

#[test]
fn tracker_changes_reach_an_open_library_and_do_not_count_a_seek() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("tracker.sqlite");
    let mut m = Model::open(&path).unwrap();
    let tracker = Library::open(&path).unwrap();
    let mut o = Observation {
        title: "Aerial Garden (2025)".into(),
        source: "example".into(),
        session: "film-1".into(),
        duration_ms: 10_000,
        at_ms: 1_000,
        state: Playback::Playing,
        ..Default::default()
    };
    tracker.observe(&o).unwrap();
    assert!(m.refresh().unwrap());
    let e = m.selected().unwrap();
    assert!(e.playing && e.watching && !e.watched);
    assert_eq!(remaining_ms(e, 50), Some(5_000));
    o.position_ms = 9_500;
    o.at_ms += 250;
    tracker.observe(&o).unwrap();
    m.refresh().unwrap();
    let e = m.selected().unwrap();
    assert_eq!(e.viewed_ms, 0);
    assert!(!e.watched);
    assert!(m.save(Edit::Position(e.id), "0:11").is_err());
}

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use gpui::{HeadlessAppContext, Keystroke};
    use std::sync::Arc;

    // Synthetic titles and playbacks use the same SQLite observations as an
    // independent tracker. There is never a demo mode in the shipped executable.
    fn demo(model: &mut Model, path: &Path) -> Library {
        let tracker = Library::open(path).unwrap();
        let mut selected = None;
        for (i, (title, minutes, played)) in [
            ("Ambergate (2025)", 94, 5 * 60 + 3),
            ("Brightwater S02E06", 42, 16 * 60 + 48),
            ("City Lanterns E15", 24, 6 * 60 + 21),
            ("Garden Signal E05", 24, 23 * 60 + 17),
            ("Low Orbit S02E16", 51, 34 * 60 + 42),
            ("Night Ferry S01E02", 44, 0),
            ("The Quiet Coast (2025)", 115, 26 * 60 + 8),
            ("Wind on Mars (2024)", 107, 0),
        ]
        .into_iter()
        .enumerate()
        {
            if played == 0 {
                tracker.add(title).unwrap();
                continue;
            }
            let mut sample = Observation {
                title: title.into(),
                source: "sample".into(),
                session: format!("fixture-{i}"),
                duration_ms: minutes * 60_000,
                rate: 8.0,
                at_ms: 1_790_000_000_000,
                state: Playback::Playing,
                ..Default::default()
            };
            let e = tracker.observe(&sample).unwrap().unwrap();
            if i == 1 || i == 3 {
                tracker.set_favorite(e.id, true).unwrap();
            }
            if i == 1 {
                selected = Some(e.id);
            }
            while sample.position_ms < played * 1000 {
                let advance = (played * 1000 - sample.position_ms).min(80_000);
                sample.position_ms += advance;
                sample.at_ms += (advance / 8) as i64;
                if sample.position_ms == played * 1000 && i != 1 {
                    sample.state = Playback::Paused;
                }
                tracker.observe(&sample).unwrap();
            }
        }
        model.refresh().unwrap();
        model.sort = model::Sort::Name;
        model.selected = selected;
        model.refilter();
        let e = model.selected().unwrap();
        assert!(e.playing && e.watching && !e.watched);
        assert_eq!(e.coverage_percent(), 40.0);
        assert_eq!(model.data.titles.iter().filter(|e| e.watched).count(), 2);
        tracker
    }

    #[test]
    fn gpui_typed_title_enter_search_escape() {
        let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
            "DejaVu Sans",
        )));
        cx.update(bindings);
        let path = Path::new(":memory:");
        let model = Model::open(path).unwrap();
        let window = cx
            .open_window(size(px(1120.), px(720.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        let mut keys = |s: &'static str| {
            for k in s.split_whitespace() {
                cx.run_until_parked();
                cx.update_window(window.into(), |_, w, cx| {
                    w.dispatch_keystroke(Keystroke::parse(k).unwrap(), cx);
                })
                .unwrap();
            }
            cx.run_until_parked();
            window
                .update(&mut cx, |ui, _, _| {
                    (
                        ui.model.data.titles.len(),
                        ui.model.visible.len(),
                        ui.edit,
                        ui.model.query.clone(),
                    )
                })
                .unwrap()
        };
        assert_eq!(
            keys("s k y space s 0 1 e 0 3 enter"),
            (1, 1, None, String::new())
        );
        assert_eq!(keys("ctrl-f z z"), (1, 0, None, "zz".to_string()));
        assert_eq!(keys("escape"), (1, 1, None, String::new()));
    }

    fn drop_fixture(cx: &mut HeadlessAppContext, window: gpui::WindowHandle<Desktop>) {
        use gpui::{ExternalPaths, FileDropEvent, PlatformInput, point};
        let position = point(px(350.), px(300.));
        let paths = ExternalPaths(
            [
                "/fixture/Brightwater.S02E07.1080p.mkv",
                "/fixture/The Quiet Coast (2025).mp4",
                "/fixture/City Lanterns E16.webm",
                "/fixture/Subtitles.srt",
            ]
            .into_iter()
            .map(std::path::PathBuf::from)
            .collect(),
        );
        cx.update_window(window.into(), |_, w, cx| {
            w.draw(cx).clear(cx);
            w.dispatch_event(
                PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position,
                    ..Default::default()
                }),
                cx,
            );
        })
        .unwrap();
        for event in [
            FileDropEvent::Entered { position, paths },
            FileDropEvent::Pending { position },
            FileDropEvent::Submit { position },
            FileDropEvent::Ended,
        ] {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, w, cx| {
                w.dispatch_event(PlatformInput::FileDrop(event), cx);
            })
            .unwrap();
        }
        cx.run_until_parked();
    }

    #[test]
    fn gpui_external_drop_review_protects_drafts_and_requires_confirmation() {
        let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
            "DejaVu Sans",
        )));
        cx.update(bindings);
        let path = Path::new(":memory:");
        let model = Model::open(path).unwrap();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        let send = |cx: &mut HeadlessAppContext, key: &'static str| {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, w, cx| {
                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        send(&mut cx, "x");
        window
            .update(&mut cx, |ui, _, cx| {
                assert_eq!(ui.field.read(cx).text(), "x")
            })
            .unwrap();
        drop_fixture(&mut cx, window);
        window
            .update(&mut cx, |ui, _, cx| {
                assert!(ui.review.is_none());
                assert!(ui.error.is_some());
                assert_eq!(ui.field.read(cx).text(), "x");
            })
            .unwrap();
        send(&mut cx, "escape");
        drop_fixture(&mut cx, window);
        window
            .update(&mut cx, |ui, _, _| {
                assert_eq!(ui.review.as_ref().unwrap().selected(), 3);
                assert!(ui.model.data.titles.is_empty());
            })
            .unwrap();
        send(&mut cx, "escape");
        window
            .update(&mut cx, |ui, _, _| {
                assert!(ui.review.is_none());
                assert!(ui.model.data.titles.is_empty());
            })
            .unwrap();
        drop_fixture(&mut cx, window);
        window
            .update(&mut cx, |ui, w, cx| {
                ui.act(Command::Toggle(0), w, cx);
                ui.act(Command::Apply(Apply::Import), w, cx);
                assert_eq!(ui.model.data.titles.len(), 2);
                assert!(ui.review.is_none());
                ui.act(Command::Bulk, w, cx);
                ui.act(Command::All(true), w, cx);
                ui.act(Command::Toggle(0), w, cx);
                ui.act(Command::Apply(Apply::Mark(true)), w, cx);
                assert_eq!(ui.model.data.titles.iter().filter(|e| e.watched).count(), 1);
                assert!(ui.review.is_none());
            })
            .unwrap();
    }

    #[test]
    fn gpui_watch_history_follows_journal_and_opens_exact_filtered_out_episode() {
        let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
            "DejaVu Sans",
        )));
        cx.update(bindings);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("events.sqlite3");
        let writer = Library::open(&path).unwrap();
        let first = writer.add("Weather S02E01").unwrap();
        let second = writer.add("Weather S02E02").unwrap();
        writer.set_favorite(first.id, true).unwrap();
        writer.set_watched(first.id, true).unwrap();
        let model = Model::open(&path).unwrap();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, &path, w, cx))
            })
            .unwrap();
        let send = |cx: &mut HeadlessAppContext, key: &'static str| {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, w, cx| {
                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        window
            .update(&mut cx, |ui, w, cx| {
                ui.act(Command::Filter(Filter::Favorites), w, cx)
            })
            .unwrap();
        send(&mut cx, "ctrl-h");
        window
            .update(&mut cx, |ui, _, _| {
                assert_eq!(ui.history.as_ref().unwrap().rows().count(), 1);
            })
            .unwrap();
        writer.set_watched(second.id, true).unwrap();
        send(&mut cx, "ctrl-r");
        window
            .update(&mut cx, |ui, w, cx| {
                assert_eq!(ui.history.as_ref().unwrap().rows().count(), 2);
                ui.act(Command::FilterHistory(Some(first.id)), w, cx);
                assert_eq!(ui.history.as_ref().unwrap().rows().count(), 1);
            })
            .unwrap();
        send(&mut cx, "escape");
        window
            .update(&mut cx, |ui, _, _| {
                assert!(ui.history.is_none());
                assert_eq!(ui.model.filter, Filter::Favorites);
                assert_eq!(ui.model.selected, Some(first.id));
            })
            .unwrap();
        send(&mut cx, "ctrl-h");
        window
            .update(&mut cx, |ui, w, cx| {
                ui.act(Command::CloseHistory(Some(second.id)), w, cx);
                assert!(ui.history.is_none());
                assert_eq!(ui.model.filter, Filter::Library);
                assert_eq!(ui.model.selected().unwrap().episode, Some(2));
            })
            .unwrap();
        assert_eq!(writer.events(0).unwrap().len(), 2);
    }

    #[test]
    fn gpui_media_players_open_is_inert_and_escape_preserves_the_editor() {
        let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
            "DejaVu Sans",
        )));
        cx.update(bindings);
        let path = Path::new(":memory:");
        let model = Model::open(path).unwrap();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        let send = |cx: &mut HeadlessAppContext, key: &'static str| {
            cx.run_until_parked();
            cx.update_window(window.into(), |_, w, cx| {
                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        send(&mut cx, "a");
        send(&mut cx, "ctrl-p");
        window
            .update(&mut cx, |ui, w, cx| {
                assert!(ui.players.show && ui.players.found.is_none());
                assert_eq!(ui.players.phase, Phase::Off);
                ui.act(Command::StartPlayers, w, cx);
                assert!(!ui.players.active());
                // Only the fixture provides IDs. Neither discovery nor tracking is run.
                ui.players.found = Some(vec![("VLC".into(), false), ("VLC-beta".into(), false)]);
                ui.act(Command::ChoosePlayer(0), w, cx);
                assert_eq!(ui.players.selected().collect::<Vec<_>>(), vec!["VLC"]);
            })
            .unwrap();
        send(&mut cx, "escape");
        window
            .update(&mut cx, |ui, _, cx| {
                assert!(!ui.players.show && !ui.players.active());
                assert!(ui.players.found.is_none());
                assert!(ui.model.data.titles.is_empty());
                assert_eq!(ui.field.read(cx).text(), "a");
            })
            .unwrap();
    }

    // Render the Windows control layout on Linux with explicitly supplied test IDs.
    // No runtime switch, platform request, or real discovery is made by this test.
    struct WindowsControls(Entity<Desktop>);
    impl Render for WindowsControls {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0.update(cx, |ui, cx| ui.player_panel(true, true, cx))
        }
    }

    fn capture_windows_layout(cx: &mut HeadlessAppContext, out: &Path) {
        let path = Path::new(":memory:");
        let model = Model::open(path).unwrap();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                let desktop = cx.new(|cx| {
                    let mut ui = Desktop::new(model, path, w, cx);
                    ui.players.show = true;
                    ui.players.found = Some(vec![
                        ("FixturePlayer".into(), true),
                        ("FixturePlayer-beta".into(), false),
                        ("Unselected browser".into(), false),
                    ]);
                    ui
                });
                cx.new(|_| WindowsControls(desktop))
            })
            .unwrap();
        cx.run_until_parked();
        let image = cx.capture_screenshot(window.into()).unwrap();
        assert_eq!(image.dimensions(), (1440, 968));
        image
            .save(out.join("windows-player-layout-fixture.png"))
            .unwrap();
    }

    /// Real GPUI/WGPU scene capture, no display server, external title data or providers.
    /// MIRUSYNC_SHOTS must name an existing disposable output directory.
    #[test]
    #[ignore = "requires a Vulkan adapter and MIRUSYNC_SHOTS"]
    fn capture_library() {
        let out =
            std::path::PathBuf::from(std::env::var_os("MIRUSYNC_SHOTS").expect("MIRUSYNC_SHOTS"));
        let mut cx = HeadlessAppContext::with_platform(
            Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans")),
            Arc::new(()),
            gpui_platform::current_headless_renderer,
        );
        cx.update(bindings);
        for (name, width, height) in [
            ("library", 1180., 766.),
            ("small", 720., 484.),
            ("empty", 1180., 766.),
            ("bulk", 1180., 766.),
            ("history", 1180., 766.),
            ("history-small", 720., 484.),
            ("players", 720., 484.),
            ("import", 720., 484.),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("demo.db");
            let mut model = Model::open(&path).unwrap();
            // Keep the live producer open for the entire shot; its Drop clears playback.
            let populated = !matches!(name, "empty" | "import");
            let _tracker = populated.then(|| demo(&mut model, &path));
            let window = cx
                .open_window(size(px(width), px(height)), |w, cx| {
                    cx.new(|cx| Desktop::new(model, &path, w, cx))
                })
                .unwrap();
            cx.run_until_parked();
            window
                .update(&mut cx, |ui, _, _| {
                    assert_eq!(ui.expiry.is_some(), populated);
                    assert_eq!(ui.model.selected().is_some_and(|e| e.playing), populated);
                })
                .unwrap();
            if name == "import" {
                drop_fixture(&mut cx, window);
            }
            if name == "bulk" || name == "import" {
                window
                    .update(&mut cx, |ui, w, cx| {
                        if name == "bulk" {
                            ui.act(Command::Bulk, w, cx);
                            ui.act(Command::Toggle(1), w, cx);
                            ui.act(Command::Toggle(2), w, cx);
                        } else {
                            ui.act(Command::Toggle(1), w, cx);
                        }
                        assert_eq!(ui.review.as_ref().unwrap().selected(), 2);
                    })
                    .unwrap();
                cx.run_until_parked();
            }
            if name.starts_with("history") {
                window
                    .update(&mut cx, |ui, w, cx| {
                        ui.act(Command::History, w, cx);
                        assert!(ui.history.as_ref().unwrap().rows().count() > 0);
                    })
                    .unwrap();
                cx.run_until_parked();
            }
            if name == "players" {
                window
                    .update(&mut cx, |ui, w, cx| {
                        ui.act(Command::Players, w, cx);
                        assert!(
                            ui.players.show && ui.players.found.is_none() && !ui.players.active()
                        );
                    })
                    .unwrap();
                cx.run_until_parked();
            }
            let image = cx.capture_screenshot(window.into()).unwrap();
            assert_eq!(image.dimensions(), (width as u32 * 2, height as u32 * 2));
            image.save(out.join(format!("{name}.png"))).unwrap();
        }
        capture_windows_layout(&mut cx, &out);
    }
}

#[test]
fn external_tracker_commit_wakes_an_idle_desktop_without_polling() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("shared.db");
    let mut ui = Model::open(&path).unwrap();
    let writer = Library::open(&path).unwrap();
    let (_watcher, receiver) = changes::subscribe(&path).unwrap();
    let (wake, done) = std::sync::mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let _ = wake.send(receiver.recv_blocking().is_ok());
    });
    writer.add("Windrose S01E02").unwrap();
    assert!(
        done.recv_timeout(Duration::from_secs(3)).unwrap(),
        "No filesystem notification"
    );
    worker.join().unwrap();
    assert!(ui.refresh().unwrap());
    assert_eq!(ui.selected().unwrap().episode, Some(2));
}

#[test]
fn item_controls_respect_privacy_overrides_rewatch_and_aliases() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("private.sqlite");
    let mut ui = Model::open(&path).unwrap();
    let tracker = Library::open(&path).unwrap();
    let mut sample = Observation {
        title: "First title E02".into(),
        source: "player".into(),
        session: "pass1".into(),
        duration_ms: 10_000,
        at_ms: 1_000,
        state: Playback::Playing,
        ..Default::default()
    };
    tracker
        .set_kind_threshold(MediaKind::Anime, Some(65))
        .unwrap();
    tracker.set_source_threshold("player", Some(80)).unwrap();
    let id = tracker.observe(&sample).unwrap().unwrap().id;
    sample.position_ms = 4_000;
    sample.at_ms += 4_000;
    tracker.observe(&sample).unwrap();
    ui.refresh().unwrap();
    assert_eq!(ui.details().unwrap().unwrap().threshold, Some(80));
    assert!(ui.expiry_ms().unwrap().is_some());
    ui.set_ignored(id, true).unwrap();
    assert!(ui.details().unwrap().unwrap().ignored);
    assert_eq!(ui.expiry_ms().unwrap(), None);
    assert_eq!(ui.details().unwrap().unwrap().threshold, Some(65));
    ui.save(Edit::Rename(id), "Better name E02").unwrap();
    sample.at_ms += 1_000;
    assert!(tracker.observe(&sample).unwrap().is_none());
    ui.set_ignored(id, false).unwrap();
    assert!(!ui.details().unwrap().unwrap().ignored);
    // An ignored sample cannot later be replayed as new viewing evidence.
    assert!(tracker.observe(&sample).unwrap().is_none());
    sample.at_ms += 1_000;
    assert!(tracker.observe(&sample).unwrap().is_some());
    ui.refresh().unwrap();
    assert_eq!(ui.selected().unwrap().viewed_ms, 4_000);
    ui.start_rewatch(id).unwrap();
    assert_eq!(ui.selected().unwrap().viewed_ms, 0);
    assert_eq!(ui.selected().unwrap().position_ms, 0);
    assert!(!ui.selected().unwrap().playing);
}

#[test]
fn manual_category_and_keyboard_endpoints_survive_a_large_filter() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("categories.sqlite");
    let starter = Library::open(&path).unwrap();
    let titles: Vec<_> = (0..=1000)
        .map(|n| format!("Project Nebula S01E{n:04}"))
        .collect();
    starter
        .add_many(&titles.iter().map(String::as_str).collect::<Vec<_>>())
        .unwrap();
    let mut ui = Model::open(&path).unwrap();
    assert_eq!(ui.visible.len(), 1001);
    let mut review = Review::statuses(&ui);
    review.select_all(true);
    assert_eq!(review.selected(), 1001);
    assert_eq!(
        review.apply(&mut ui, Apply::Mark(true)).unwrap(),
        "1001 updated"
    );
    assert!(starter.list().unwrap().iter().all(|e| e.watched));
    assert_eq!(starter.events(0).unwrap().len(), 1001);
    ui.step(isize::MAX);
    assert_eq!(ui.selected_index(), Some(1000));
    ui.step(isize::MIN);
    assert_eq!(ui.selected_index(), Some(0));
    ui.query = "e0999".into();
    ui.refilter();
    assert_eq!(ui.selected().unwrap().episode, Some(999));
    let id = ui.selected.unwrap();
    ui.set_kind(id, MediaKind::Anime).unwrap();
    assert!(ui.set_kind(id, MediaKind::Movie).is_err());
    assert_eq!(starter.get(id).unwrap().kind, MediaKind::Anime);
    ui.save(Edit::Add, "Map without a year").unwrap();
    ui.set_kind(ui.selected.unwrap(), MediaKind::Movie).unwrap();
    assert_eq!(ui.selected().unwrap().kind, MediaKind::Movie);
}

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

    fn demo(model: &mut Model) {
        for title in [
            "Cloud Atlas (2012)",
            "Night Ferry S01E02",
            "Garden Signal E05",
            "The Quiet Coast (2025)",
            "Low Orbit S02E16",
            "Wind on Mars (2024)",
            "City Lanterns E15",
            "Northbound S02E06",
        ] {
            model.save(Edit::Add, title).unwrap();
        }
        let id = model.selected.unwrap();
        model.set_favorite(id, true).unwrap();
        model.save(Edit::Position(id), "13:05").unwrap();
        let ids: Vec<_> = model.data.titles.iter().map(|e| e.id).collect();
        model.set_watched(ids[2], true).unwrap();
        model.set_favorite(ids[4], true).unwrap();
        model.set_watched(ids[5], true).unwrap();
        model.selected = Some(id);
        model.refilter();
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
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("demo.db");
            let mut model = Model::open(&path).unwrap();
            if name != "empty" {
                demo(&mut model);
            }
            let window = cx
                .open_window(size(px(width), px(height)), |w, cx| {
                    cx.new(|cx| Desktop::new(model, &path, w, cx))
                })
                .unwrap();
            cx.run_until_parked();
            let image = cx.capture_screenshot(window.into()).unwrap();
            assert_eq!(image.dimensions(), (width as u32 * 2, height as u32 * 2));
            image.save(out.join(format!("{name}.png"))).unwrap();
        }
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

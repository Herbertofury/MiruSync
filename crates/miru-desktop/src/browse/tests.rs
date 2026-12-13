//! Real GPUI command dispatch and SQLite; the host is explicitly a recording
//! test double on Linux, not proof of a WebView2 runtime or a SIMKL session.
use super::*;
use crate::{Command, Edit, Filter, Model, bindings};
use gpui::{HeadlessAppContext, Keystroke, WindowHandle, px, size};
use miru_core::Library;
use std::{cell::RefCell, path::Path, rc::Rc, sync::Arc};

const ANIME: &str = "https://simkl.com/anime/37226/sword-art-online";
const MATCH: &str = "https://simkl.com/anime/37226/sword-art-online/episode-12";
const MISMATCH: &str = "https://simkl.com/anime/37226/sword-art-online/episode-2";
const SHOW: &str = "https://simkl.com/tv/2090/the-walking-dead";
const EPISODE: &str = "https://simkl.com/tv/2090/the-walking-dead/season-1/episode-4";

fn setup(path: &Path) -> (HeadlessAppContext, WindowHandle<Desktop>, i64) {
    let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
        "DejaVu Sans",
    )));
    cx.update(bindings);
    let mut model = Model::open(path).unwrap();
    model
        .save(Edit::Add, "The Walking Dead (2010) S01E04")
        .unwrap();
    let id = model.selected.unwrap();
    model.set_favorite(id, true).unwrap();
    model.set_watched(id, true).unwrap();
    model.filter = Filter::Favorites;
    model.refilter();
    let window = cx
        .open_window(size(px(720.), px(484.)), |w, cx| {
            cx.new(|cx| Desktop::new(model, path, w, cx))
        })
        .unwrap();
    cx.run_until_parked();
    (cx, window, id)
}

fn key(cx: &mut HeadlessAppContext, window: WindowHandle<Desktop>, name: &'static str) {
    cx.update_window(window.into(), |_, w, cx| {
        w.dispatch_keystroke(Keystroke::parse(name).unwrap(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn paste(ui: &Desktop, w: &mut Window, cx: &mut Context<Desktop>, value: &'static str) {
    let pane = ui.browse.pane.as_ref().unwrap();
    pane.input
        .update(cx, |input, cx| input.set(value, PROMPT, w, cx));
}

#[test]
fn keyboard_fallback_preserves_editor_and_exact_selected_card() {
    let (mut cx, window, id) = setup(Path::new(":memory:"));
    window
        .update(&mut cx, |ui, w, cx| {
            ui.begin(Edit::Rename(id), w, cx);
            ui.field.update(cx, |input, cx| {
                input.set("My unsaved correction", "Draft", w, cx)
            });
        })
        .unwrap();
    cx.run_until_parked();
    key(&mut cx, window, "ctrl-b");
    window
        .update(&mut cx, |ui, w, cx| {
            paste(ui, w, cx, SHOW);
            assert_eq!(
                ui.browse_target(Target::Card, cx).unwrap().as_str(),
                EPISODE
            );
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(&mut cx, |ui, w, cx| {
            ui.act(Command::Browse(Action::Open(Target::Card)), w, cx);
            let pane = ui.browse.pane.as_ref().unwrap();
            assert_eq!(pane.message.as_deref(), Some(UNSUPPORTED));
            assert!(pane.page.is_none());
            ui.act(Command::Watched(id, false), w, cx);
            assert!(ui.model.selected().unwrap().watched);
        })
        .unwrap();
    cx.run_until_parked();
    key(&mut cx, window, "escape");
    window
        .update(&mut cx, |ui, w, cx| {
            assert!(ui.browse.pane.is_none());
            assert_eq!(ui.edit, Some(Edit::Rename(id)));
            assert_eq!(ui.field.read(cx).text(), "My unsaved correction");
            assert!(ui.field.focus_handle(cx).is_focused(w));
            assert_eq!(ui.model.filter, Filter::Favorites);
            assert_eq!(ui.model.selected, Some(id));
        })
        .unwrap();
}

#[test]
fn changed_card_rejects_stale_page_even_before_a_refresh() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("two-windows.sqlite");
    let (mut cx, window, id) = setup(&path);
    let other = Library::open(&path).unwrap();
    window
        .update(&mut cx, |ui, w, cx| {
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            paste(ui, w, cx, SHOW);
            other.rename(id, "Other Series S01E04").unwrap();
            ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                panic!("stale card opened")
            });
            assert_eq!(
                ui.browse.pane.as_ref().unwrap().message.as_deref(),
                Some(CHANGED)
            );
            assert!(ui.browse.links.is_empty());
            assert_eq!(
                ui.browse_target(Target::Home, cx).unwrap().as_str(),
                link::HOME
            );
            ui.close_browse(w, cx);
            ui.refresh(false, cx);
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            assert!(
                ui.browse
                    .pane
                    .as_ref()
                    .unwrap()
                    .input
                    .read(cx)
                    .text()
                    .is_empty()
            );
        })
        .unwrap();
}

#[derive(Default)]
struct Record {
    commands: Vec<&'static str>,
    dropped: usize,
}
struct RecordingChild(Rc<RefCell<Record>>, &'static str);
impl Drop for RecordingChild {
    fn drop(&mut self) {
        self.0.borrow_mut().dropped += 1;
    }
}
impl Child for RecordingChild {
    fn public_page(&self) -> Option<Link> {
        Link::from_public_media(self.1.into())
    }

    fn navigate(&self, command: Nav) -> Result<(), &'static str> {
        self.0.borrow_mut().commands.push(match command {
            Nav::Back => "back",
            Nav::Forward => "forward",
            Nav::Reload => "reload",
        });
        Ok(())
    }
    fn resize(&self, _: &Window) -> Result<(), &'static str> {
        Ok(())
    }
}

#[test]
fn real_card_command_opens_only_after_click_and_drops_child_without_writing_history() {
    let (mut cx, window, id) = setup(Path::new(":memory:"));
    let record = Rc::new(RefCell::new(Record::default()));
    let (alerts, before, events) = window
        .update(&mut cx, |ui, w, cx| {
            let before = ui.model.shared_library().list().unwrap();
            let events = ui.model.events_since(0).unwrap();
            assert_eq!(events.len(), 1);
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            let pane = ui.browse.pane.as_ref().unwrap();
            assert!(pane.page.is_none());
            assert!(pane.input.read(cx).text().is_empty());
            paste(ui, w, cx, "https://api.simkl.com/redirect?to=watched");
            ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                panic!("non-media link opened")
            });
            assert!(ui.browse.pane.as_ref().unwrap().message.is_some());
            paste(ui, w, cx, SHOW);
            let mut channel = None;
            ui.browse_with(Action::Open(Target::Card), w, cx, |_, link, send| {
                assert_eq!(link.as_str(), EPISODE);
                channel = Some(send);
                Ok(Box::new(RecordingChild(record.clone(), SHOW)))
            });
            ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                panic!("double open")
            });
            (channel.unwrap(), before, events)
        })
        .unwrap();
    cx.run_until_parked();
    alerts.try_send("Blocked a test popup").unwrap();
    cx.run_until_parked();
    window
        .update(&mut cx, |ui, w, cx| {
            assert_eq!(
                ui.browse.pane.as_ref().unwrap().message.as_deref(),
                Some("Blocked a test popup")
            );
            for nav in [Nav::Back, Nav::Forward, Nav::Reload] {
                ui.act(Command::Browse(Action::Navigate(nav)), w, cx);
            }
            assert_eq!(record.borrow().commands, ["back", "forward", "reload"]);
            ui.act(Command::Browse(Action::Close), w, cx);
            assert_eq!(record.borrow().dropped, 1);
            assert_eq!(ui.model.shared_library().list().unwrap(), before);
            assert_eq!(ui.model.events_since(0).unwrap(), events);
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            let pane = ui.browse.pane.as_ref().unwrap();
            assert_eq!(pane.input.read(cx).text(), EPISODE);
            assert!(pane.page.is_none());
            assert!(pane.message.is_none());
        })
        .unwrap();
    cx.run_until_parked();
    assert!(alerts.is_closed());
}

#[test]
fn choose_current_public_page_stages_the_episode_but_never_auto_opens_or_saves_it() {
    let (mut cx, window, id) = setup(Path::new(":memory:"));
    let record = Rc::new(RefCell::new(Record::default()));
    window
        .update(&mut cx, |ui, w, cx| {
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            ui.browse_with(Action::Open(Target::Home), w, cx, |_, link, _| {
                assert_eq!(link.as_str(), link::HOME);
                Ok(Box::new(RecordingChild(record.clone(), SHOW)))
            });
            ui.act(Command::Browse(Action::ChoosePage), w, cx);
            assert_eq!(record.borrow().dropped, 1);
            let pane = ui.browse.pane.as_ref().unwrap();
            assert!(pane.page.is_none());
            assert_eq!(pane.input.read(cx).text(), EPISODE);
            assert!(ui.browse.links.is_empty());
            ui.act(Command::Browse(Action::Open(Target::Card)), w, cx);
            assert!(ui.browse.links.contains_key(&id));
            ui.act(Command::Browse(Action::Forget), w, cx);
            assert!(ui.browse.links.is_empty());
            assert!(
                ui.browse
                    .pane
                    .as_ref()
                    .unwrap()
                    .input
                    .read(cx)
                    .text()
                    .is_empty()
            );
        })
        .unwrap();
}

#[test]
fn anime_use_page_preserves_the_draft_on_number_mismatch_or_stale_identity() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("anime.sqlite");
    let (mut cx, window, _) = setup(&path);
    let other = Library::open(&path).unwrap();
    window
        .update(&mut cx, |ui, w, cx| {
            ui.model.filter = Filter::Library;
            ui.model.save(Edit::Add, "Moon Show E12").unwrap();
            let id = ui.model.selected.unwrap();
            let before = other.list().unwrap();
            let events = ui.model.events_since(0).unwrap();
            ui.act(Command::OpenBrowse(Some(id)), w, cx);
            paste(ui, w, cx, ANIME);
            for (page, expected) in [(MISMATCH, "SIMKL episode 2"), (MATCH, CHANGED)] {
                ui.browse_with(Action::Open(Target::Home), w, cx, |_, _, _| {
                    Ok(Box::new(RecordingChild(Default::default(), page)))
                });
                if page == MATCH {
                    other.rename(id, "Moon Show E13").unwrap();
                }
                ui.act(Command::Browse(Action::ChoosePage), w, cx);
                let pane = ui.browse.pane.as_ref().unwrap();
                assert!(pane.message.as_deref().unwrap_or("").contains(expected));
                assert!(pane.page.is_some());
                assert_eq!(pane.input.read(cx).text(), ANIME);
                assert!(ui.browse.links.is_empty());
                assert_eq!(ui.model.events_since(0).unwrap(), events);
                if page == MISMATCH {
                    assert_eq!(other.list().unwrap(), before);
                }
                ui.act(Command::Browse(Action::EditLink), w, cx);
            }
        })
        .unwrap();
}

// Linux/WGPU projects the Windows layout only. This wrapper does not create a
// WebView2 child or capture any website, browser profile or user content.
struct WindowsLayout(crate::Entity<Desktop>);

impl gpui::Render for WindowsLayout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        self.0.update(cx, |ui, cx| {
            ui.browse_panel(ui.browse.pane.as_ref().unwrap(), true, true, cx)
        })
    }
}

#[test]
#[ignore = "requires a Vulkan adapter and MIRUSYNC_SHOTS"]
fn capture_browse() {
    let out = std::path::PathBuf::from(std::env::var_os("MIRUSYNC_SHOTS").unwrap());
    let mut cx = HeadlessAppContext::with_platform(
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans")),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(bindings);
    for (width, height) in [(720., 484.), (1180., 766.)] {
        let path = Path::new(":memory:");
        let mut model = Model::open(path).unwrap();
        model
            .save(Edit::Add, "The Walking Dead (2010) S01E04")
            .unwrap();
        let window = cx
            .open_window(size(px(width), px(height)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        cx.run_until_parked();
        let card = cx.capture_screenshot(window.into()).unwrap();
        assert_eq!(card.dimensions(), (width as u32 * 2, height as u32 * 2));
        card.save(out.join(format!("browse-card-{width}.png")))
            .unwrap();
        key(&mut cx, window, "ctrl-b");
        let desktop = window
            .update(&mut cx, |ui, w, cx| {
                paste(ui, w, cx, SHOW);
                assert_eq!(
                    ui.browse_target(Target::Card, cx).unwrap().as_str(),
                    EPISODE
                );
                cx.entity()
            })
            .unwrap();
        cx.run_until_parked();
        let form = cx.capture_screenshot(window.into()).unwrap();
        assert_eq!(form.dimensions(), card.dimensions());
        form.save(out.join(format!("browse-fallback-{width}.png")))
            .unwrap();
        if width == 720. {
            let fixture = cx
                .open_window(size(px(width), px(height)), |_, cx| {
                    cx.new(|_| WindowsLayout(desktop))
                })
                .unwrap();
            cx.run_until_parked();
            let layout = cx.capture_screenshot(fixture.into()).unwrap();
            assert_eq!(layout.dimensions(), card.dimensions());
            layout
                .save(out.join("browse-windows-layout-fixture.png"))
                .unwrap();
        }
    }
}

#[cfg(debug_assertions)]
fn click(screen: &mut gpui::VisualTestContext, selector: &'static str) {
    screen.run_until_parked();
    screen.update(|w, cx| w.draw(cx).clear(cx));
    let position = screen
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"))
        .center();
    assert!(
        position.x >= px(0.)
            && position.x < px(720.)
            && position.y >= px(0.)
            && position.y < px(484.)
    );
    screen.simulate_mouse_move(position, None, gpui::Modifiers::none());
    screen.simulate_click(position, gpui::Modifiers::none());
    screen.run_until_parked();
}

// Hit-test the actual rendered card controls. GPUI records selectors only in
// debug builds. Clipboard text and OS launches go to its isolated test platform.
#[cfg(debug_assertions)]
#[test]
fn compact_card_click_paste_external_and_return_use_rendered_controls() {
    use gpui::{ClipboardItem, TestAppContext, TestDispatcher, VisualTestContext};
    let mut cx = TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans")),
    );
    cx.update(bindings);
    let path = Path::new(":memory:");
    let mut model = Model::open(path).unwrap();
    model
        .save(Edit::Add, "The Walking Dead (2010) S01E04")
        .unwrap();
    let selected = model.selected;
    let window = cx.open_window(size(px(720.), px(484.)), |w, cx| {
        Desktop::new(model, path, w, cx)
    });
    let mut screen = VisualTestContext::from_window(window.into(), &cx);
    click(&mut screen, "browse-card");
    screen.write_to_clipboard(ClipboardItem::new_string(SHOW.into()));
    screen.simulate_keystrokes("ctrl-v");
    assert!(cx.opened_url().is_none());
    click(&mut screen, "browse-external");
    assert_eq!(cx.opened_url().as_deref(), Some(EPISODE));
    click(&mut screen, "browse-close");
    window
        .update(&mut cx, |ui, _, _| {
            assert!(ui.browse.pane.is_none());
            assert_eq!(ui.model.selected, selected);
            assert!(!ui.model.selected().unwrap().watched);
            assert!(ui.model.events_since(0).unwrap().is_empty());
        })
        .unwrap();
}

#[cfg(debug_assertions)]
#[test]
fn anime_compact_form_shows_launch_only_for_a_valid_proposal_without_sync() {
    use gpui::{TestAppContext, TestDispatcher, VisualTestContext};
    let mut cx = TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans")),
    );
    cx.update(bindings);
    let path = Path::new(":memory:");
    let mut model = Model::open(path).unwrap();
    model.save(Edit::Add, "Moon Show E12").unwrap();
    let library = model.shared_library();
    let before = library.list().unwrap();
    let window = cx.open_window(size(px(720.), px(484.)), |w, cx| {
        Desktop::new(model, path, w, cx)
    });
    let mut screen = VisualTestContext::from_window(window.into(), &cx);
    click(&mut screen, "browse-card");
    for value in [MISMATCH, ANIME] {
        window
            .update(&mut cx, |ui, w, cx| paste(ui, w, cx, value))
            .unwrap();
        screen.run_until_parked();
        screen.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(
            screen.debug_bounds("browse-external").is_some(),
            value == ANIME
        );
        assert!(screen.debug_bounds("browse-home-external").is_some());
        assert!(cx.opened_url().is_none());
        if value == MISMATCH {
            window
                .update(&mut cx, |ui, w, cx| {
                    ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                        panic!("wrong episode")
                    });
                    ui.act(Command::Browse(Action::External(Target::Card)), w, cx);
                    assert!(ui.browse.links.is_empty());
                    let reason = ui.browse.pane.as_ref().unwrap().message.as_deref().unwrap();
                    assert!(reason.contains("SIMKL episode 2"));
                    assert!(reason.contains("local episode 12"));
                })
                .unwrap();
            assert!(cx.opened_url().is_none());
        }
    }
    click(&mut screen, "browse-external");
    assert_eq!(cx.opened_url().as_deref(), Some(MATCH));
    click(&mut screen, "browse-forget");
    window
        .update(&mut cx, |ui, _, _| {
            assert!(ui.browse.links.is_empty());
            assert!(ui.model.events_since(0).unwrap().is_empty());
            assert_eq!(library.list().unwrap(), before);
        })
        .unwrap();
}

#[test]
#[ignore = "requires a Vulkan adapter and MIRUSYNC_SHOTS"]
fn capture_anime() {
    let out = std::path::PathBuf::from(std::env::var_os("MIRUSYNC_SHOTS").unwrap());
    let mut cx = HeadlessAppContext::with_platform(
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("DejaVu Sans")),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(bindings);
    for (title, url, name) in [
        ("Sword Art Online E12", ANIME, "proposal"),
        ("Sword Art Online E12", MISMATCH, "mismatch"),
        ("Moon Show OVA 02", "", "special"),
        ("Moon Show E12-13", "", "range"),
    ] {
        let path = Path::new(":memory:");
        let mut model = Model::open(path).unwrap();
        model.save(Edit::Add, title).unwrap();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        cx.run_until_parked();
        key(&mut cx, window, "ctrl-b");
        window
            .update(&mut cx, |ui, w, cx| paste(ui, w, cx, url))
            .unwrap();
        cx.run_until_parked();
        let shot = cx.capture_screenshot(window.into()).unwrap();
        assert_eq!(shot.dimensions(), (1440, 968));
        shot.save(out.join(format!("anime-{name}.png"))).unwrap();
    }
}

#![forbid(unsafe_code)]

mod browse;
mod changes;
mod history;
mod input;
mod model;
mod monitor;
mod players;
mod review;
mod view;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyBinding, Window, WindowBounds, WindowOptions,
    actions, prelude::*, px, size,
};
use history::History;
use input::TextInput;
use model::{Edit, Filter, Launch, Model, USAGE, clock, parse_args, title_with_numbers};
use players::{Phase, Players};
use review::{Apply, Review};
use std::{path::Path, time::Duration};

const INK: u32 = 0x0b1017;
const PANEL: u32 = 0x131b26;
const BORDER: u32 = 0x263544;
const TEXT: u32 = 0xeef5fb;
const MUTED: u32 = 0xa3b4c5;
const MINT: u32 = 0x70ebc1;
const BLUE: u32 = 0x88bcff;
const SEARCH: &str = "Search library";

actions!(
    miru,
    [
        NewTitle,
        OpenFiles,
        OpenHistory,
        OpenBrowse,
        OpenPlayers,
        Search,
        Refresh,
        NextFocus,
        PrevFocus,
        Close
    ]
);

fn bindings(cx: &mut App) {
    input::bindings(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-b", OpenBrowse, None),
        KeyBinding::new("cmd-b", OpenBrowse, None),
        KeyBinding::new("ctrl-p", OpenPlayers, None),
        KeyBinding::new("cmd-p", OpenPlayers, None),
        KeyBinding::new("ctrl-h", OpenHistory, None),
        KeyBinding::new("cmd-shift-h", OpenHistory, None),
        KeyBinding::new("ctrl-o", OpenFiles, None),
        KeyBinding::new("cmd-o", OpenFiles, None),
        KeyBinding::new("ctrl-n", NewTitle, None),
        KeyBinding::new("cmd-n", NewTitle, None),
        KeyBinding::new("ctrl-f", Search, None),
        KeyBinding::new("cmd-f", Search, None),
        KeyBinding::new("ctrl-r", Refresh, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("ctrl-q", Close, None),
        KeyBinding::new("cmd-q", Close, None),
        KeyBinding::new("tab", NextFocus, None),
        KeyBinding::new("shift-tab", PrevFocus, None),
    ]);
}

#[derive(Copy, Clone)]
enum Command {
    OpenBrowse(Option<i64>),
    Browse(browse::Action),
    Pick(i64),
    Filter(Filter),
    Sort,
    Refresh,
    Show(Edit),
    Save,
    Cancel,
    Clear,
    Pause,
    Star(i64, bool),
    Watched(i64, bool),
    Ignore(i64, bool),
    AskRewatch(i64),
    Rewatch(i64),
    DismissRewatch,
    Step(isize),
    KindPicker(i64),
    SetKind(i64, miru_core::MediaKind),
    OpenFiles,
    Bulk,
    Toggle(usize),
    All(bool),
    Apply(Apply),
    CancelReview,
    Players,
    FindPlayers,
    ChoosePlayer(usize),
    StartPlayers,
    StopPlayers,
    History,
    CloseHistory(Option<i64>),
    FilterHistory(Option<i64>),
}

struct Desktop {
    model: Model,
    browse: browse::Browse,
    focus: FocusHandle,
    search: Entity<TextInput>,
    field: Entity<TextInput>,
    edit: Option<Edit>,
    notice: Option<String>,
    error: Option<String>,
    _watch: Option<notify::RecommendedWatcher>,
    live: bool,
    details: Option<model::Details>,
    expiry: Option<gpui::Task<()>>,
    scroll: gpui::ScrollHandle,
    pending_rewatch: Option<i64>,
    kind_picker: Option<i64>,
    review: Option<Review>,
    history: Option<History>,
    players: Players,
    picker_pending: bool,
}

impl Desktop {
    fn new(model: Model, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::wire_shutdown(window, cx);
        let focus = cx.focus_handle();
        let search = cx.new(|cx| TextInput::new(SEARCH, cx));
        let field = cx.new(|cx| TextInput::new(Edit::Add.placeholder(), cx));
        cx.observe(&search, |this, search, cx| {
            let text = search.read(cx).text();
            if this.model.query != text {
                this.model.query = text.to_owned();
                this.model.refilter();
                this.selection_changed();
                cx.notify();
            }
        })
        .detach();
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        let watch = changes::subscribe(path).ok().map(|(watch, events)| {
            cx.spawn(async move |handle, cx| {
                while events.recv().await.is_ok() {
                    // A single transaction can emit several notifications. Wake only
                    // on a write and let SQLite finish publishing its WAL commit.
                    cx.background_executor()
                        .timer(Duration::from_millis(28))
                        .await;
                    while events.try_recv().is_ok() {}
                    if handle
                        .update(cx, |this, cx| this.refresh(false, cx))
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = handle.update(cx, |this, cx| {
                    this.live = false;
                    cx.notify();
                });
            })
            .detach();
            watch
        });
        let mut this = Self {
            model,
            focus,
            search,
            field,
            edit: None,
            notice: None,
            error: None,
            live: watch.is_some(),
            _watch: watch,
            details: None,
            expiry: None,
            scroll: gpui::ScrollHandle::new(),
            pending_rewatch: None,
            kind_picker: None,
            review: None,
            history: None,
            browse: browse::Browse::default(),
            players: Players::default(),
            picker_pending: false,
        };
        // Close the small race between the first SQLite read and installing the watcher.
        this.refresh(false, cx);
        if this.model.data.titles.is_empty() {
            this.begin(Edit::Add, window, cx);
        } else {
            window.focus(&this.focus, cx);
        }
        this
    }

    fn read_details(&mut self) -> bool {
        let before = self.details;
        match self.model.details() {
            Ok(next) => self.details = next,
            Err(e) => {
                self.details = None;
                self.error = Some(e.to_string());
                return true;
            }
        }
        if self.details.map(|d| d.id) != self.pending_rewatch {
            self.pending_rewatch = None;
        }
        if self.details.map(|d| d.id) != self.kind_picker {
            self.kind_picker = None;
        }
        self.details != before
    }

    fn selection_changed(&mut self) {
        if self.model.selected != self.details.map(|d| d.id) {
            self.read_details();
        }
        if let Some(index) = self.model.selected_index() {
            self.scroll.scroll_to_item(index);
        }
    }

    fn schedule_expiry(&mut self, cx: &mut Context<Self>) {
        // Maintain a single deadline while a player is active. A missed stop
        // event must not pin "Playing now" forever. Nothing runs at idle.
        self.expiry = None;
        if !self.model.data.titles.iter().any(|e| e.playing) {
            return;
        }
        let ms = match self.model.expiry_ms() {
            Ok(Some(ms)) => ms,
            // A lease can cross the exact boundary between list() and this read.
            Ok(None) => 1,
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        self.expiry = Some(cx.spawn(async move |handle, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms))
                .await;
            let _ = handle.update(cx, |this, cx| this.refresh(false, cx));
        }));
    }

    fn refresh(&mut self, explicit: bool, cx: &mut Context<Self>) {
        match self.model.refresh() {
            Ok(changed) => {
                if explicit {
                    self.error = None;
                    self.notice = Some("Library refreshed".to_string());
                }
                if self.model.data.paused {
                    self.players.stop();
                }
                let updated = self.read_details();
                self.schedule_expiry(cx);
                let appended = if let Some(history) = self.history.as_mut() {
                    match history.update(&self.model) {
                        Ok(appended) => appended,
                        Err(e) => {
                            self.error = Some(e.to_string());
                            false
                        }
                    }
                } else {
                    false
                };
                if changed || appended || explicit || updated || self.error.is_some() {
                    cx.notify();
                }
            }
            Err(e) => {
                self.error = Some(e.to_string());
                cx.notify();
            }
        }
    }

    fn begin(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_some() {
            if self.edit == Some(edit) {
                window.focus(&self.field.focus_handle(cx), cx);
                return;
            }
            if !self.field.read(cx).text().trim().is_empty() {
                self.error = Some("Save or cancel the current edit first.".into());
                cx.notify();
                return;
            }
        }
        let initial = match edit {
            Edit::Add => String::new(),
            Edit::Position(id) | Edit::Rename(id) => {
                let Some(e) = self.model.data.titles.iter().find(|e| e.id == id) else {
                    return;
                };
                if matches!(edit, Edit::Position(_)) {
                    clock(e.position_ms)
                } else {
                    title_with_numbers(e)
                }
            }
            Edit::Threshold => self.model.data.threshold.to_string(),
        };
        self.pending_rewatch = None;
        self.kind_picker = None;
        self.edit = Some(edit);
        self.field.update(cx, |input, cx| {
            input.set(initial, edit.placeholder(), window, cx);
            input.focus_and_select(window, cx);
        });
        self.error = None;
        self.notice = None;
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set("", SEARCH, window, cx));
        self.model.query.clear();
        self.model.refilter();
        self.selection_changed();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.edit else { return };
        if let Edit::Position(id) | Edit::Rename(id) = edit
            && self.model.selected != Some(id)
        {
            self.error = Some("Select the original item to save, or cancel this edit.".into());
            cx.notify();
            return;
        }
        if self.field.read(cx).composing() {
            return;
        }
        match self.model.save(edit, self.field.read(cx).text()) {
            Ok(message) => {
                self.edit = None;
                if matches!(edit, Edit::Add | Edit::Rename(_)) {
                    self.clear_search(window, cx);
                }
                self.notice = Some(message.into());
                self.error = None;
                self.read_details();
                self.selection_changed();
                self.schedule_expiry(cx);
                window.focus(&self.focus, cx);
            }
            Err(problem) => {
                self.error = Some(problem);
                window.focus(&self.field.focus_handle(cx), cx);
            }
        }
        cx.notify();
    }

    fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.accepts_review(cx) {
            return;
        }
        self.refresh(false, cx);
        if self.error.is_some() {
            return;
        }
        match History::open(&self.model) {
            Ok(history) => {
                self.history = Some(history);
                self.pending_rewatch = None;
                self.kind_picker = None;
                window.focus(&self.focus, cx);
            }
            Err(e) => self.error = Some(e.to_string()),
        }
        cx.notify();
    }

    fn close_history(&mut self, target: Option<i64>, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        self.notice = None;
        if let Some(id) = target {
            if !self.model.data.titles.iter().any(|e| e.id == id) {
                self.error =
                    Some("This entry is unavailable. Refresh to recheck the library.".into());
                cx.notify();
                return;
            }
            self.edit = None;
            self.model.filter = Filter::Library;
            self.model.selected = Some(id);
            self.clear_search(window, cx);
        }
        self.history = None;
        if self.edit.is_some() {
            window.focus(&self.field.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn accepts_review(&mut self, cx: &mut Context<Self>) -> bool {
        if self.review.is_some()
            || self.history.is_some()
            || self.players.show
            || self.picker_pending
        {
            return false;
        }
        if self.edit.is_some() && !self.field.read(cx).text().trim().is_empty() {
            self.error = Some("Save or cancel the current edit first.".into());
            cx.notify();
            return false;
        }
        self.error = None;
        self.notice = None;
        true
    }

    fn review_files(
        &mut self,
        paths: &[std::path::PathBuf],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.accepts_review(cx) {
            return;
        }
        match Review::import(paths) {
            Ok(review) => {
                self.review = Some(review);
                window.focus(&self.focus, cx);
            }
            Err(e) => self.error = Some(e.into()),
        }
        cx.notify();
    }

    fn choose_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.accepts_review(cx) {
            return;
        }
        self.picker_pending = true;
        let selection = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Review video filenames".into()),
        });
        cx.spawn_in(window, async move |weak, cx| {
            let result = selection.await;
            let _ = weak.update_in(cx, |ui, window, cx| {
                ui.picker_pending = false;
                match result {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => ui.review_files(&paths, window, cx),
                    Ok(Ok(_)) => {},
                    _ => ui.error = Some(
                        "The file picker is unavailable. Drop video files here or enter a title instead.".into()
                    ),
                }
                cx.notify();
            });
        }).detach();
    }

    fn finish_review(&mut self, op: Option<Apply>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = self.review.as_ref() else {
            return;
        };
        self.error = None;
        if let Some(op) = op {
            match review.apply(&mut self.model, op) {
                Ok(message) => {
                    if op == Apply::Import {
                        self.clear_search(window, cx);
                        self.edit = None;
                    }
                    self.notice = Some(message);
                }
                Err(e) => {
                    self.error = Some(e);
                    cx.notify();
                    return;
                }
            }
        }
        self.review = None;
        self.read_details();
        self.selection_changed();
        self.schedule_expiry(cx);
        if self.edit.is_some() {
            window.focus(&self.field.focus_handle(cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }
    fn act(&mut self, cmd: Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.browse.pane.is_some() && !matches!(cmd, Command::Browse(_)) {
            return;
        }
        if !matches!(cmd, Command::OpenBrowse(_) | Command::Browse(_)) {
            self.error = None;
            self.notice = None;
        }
        let result = match cmd {
            Command::OpenBrowse(id) => return self.open_browse(id, window, cx),
            Command::Browse(action) => return self.browse_action(action, window, cx),
            Command::Players => return self.toggle_players(window, cx),
            Command::FindPlayers => return self.find_players(cx),
            Command::ChoosePlayer(index) => return self.player_choice(index, cx),
            Command::StartPlayers => return self.start_players(cx),
            Command::StopPlayers => {
                self.players.stop();
                cx.notify();
                return;
            }
            Command::History => return self.open_history(window, cx),
            Command::CloseHistory(id) => return self.close_history(id, window, cx),
            Command::FilterHistory(id) => {
                if let Some(history) = self.history.as_mut() {
                    history.selected = id;
                    cx.notify();
                }
                return;
            }
            Command::OpenFiles => return self.choose_files(window, cx),
            Command::Bulk => {
                if !self.accepts_review(cx) {
                    return;
                }
                self.review = Some(Review::statuses(&self.model));
                window.focus(&self.focus, cx);
                cx.notify();
                return;
            }
            Command::Toggle(index) => {
                if let Some(review) = self.review.as_mut() {
                    review.toggle(index);
                }
                cx.notify();
                return;
            }
            Command::All(yes) => {
                if let Some(review) = self.review.as_mut() {
                    review.select_all(yes);
                }
                cx.notify();
                return;
            }
            Command::Apply(op) => return self.finish_review(Some(op), window, cx),
            Command::CancelReview => return self.finish_review(None, window, cx),
            Command::Pick(id) => {
                self.model.selected = Some(id);
                Ok(())
            }
            Command::Filter(filter) => {
                self.model.filter = filter;
                self.model.refilter();
                Ok(())
            }
            Command::Sort => {
                self.model.sort = self.model.sort.next();
                self.model.refilter();
                Ok(())
            }
            Command::Show(edit) => return self.begin(edit, window, cx),
            Command::Cancel => {
                self.edit = None;
                window.focus(&self.focus, cx);
                Ok(())
            }
            Command::Save => return self.save(window, cx),
            Command::Refresh => return self.refresh(true, cx),
            Command::Clear => {
                self.model.filter = Filter::Library;
                self.clear_search(window, cx);
                Ok(())
            }
            Command::Pause => {
                if !self.model.data.paused {
                    self.players.stop();
                }
                self.model.toggle_pause()
            }
            Command::Star(id, yes) => self.model.set_favorite(id, yes),
            Command::Watched(id, yes) => self.model.set_watched(id, yes),
            Command::Step(by) => {
                self.model.step(by);
                Ok(())
            }
            Command::Ignore(id, yes) => self.model.set_ignored(id, yes),
            Command::KindPicker(id) => {
                self.kind_picker = (self.kind_picker != Some(id)).then_some(id);
                Ok(())
            }
            Command::SetKind(id, kind) => {
                if self.kind_picker != Some(id) || self.model.selected != Some(id) {
                    return;
                }
                self.kind_picker = None;
                self.model.set_kind(id, kind)
            }

            Command::AskRewatch(id) => {
                self.pending_rewatch = Some(id);
                Ok(())
            }
            Command::DismissRewatch => {
                self.pending_rewatch = None;
                Ok(())
            }
            Command::Rewatch(id) => {
                if self.pending_rewatch != Some(id) || self.model.selected != Some(id) {
                    return;
                }
                self.pending_rewatch = None;
                self.model.start_rewatch(id)
            }
        };
        if let Err(e) = result {
            self.error = Some(e.to_string());
        } else {
            if matches!(
                cmd,
                Command::Ignore(_, _)
                    | Command::Pause
                    | Command::Rewatch(_)
                    | Command::SetKind(_, _)
            ) {
                self.read_details();
                self.schedule_expiry(cx);
            }
            self.selection_changed();
        }
        cx.notify();
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.browse.pane.is_some() {
            return self.browse_key(&event.keystroke, window, cx);
        }
        if self.players.show {
            if event.keystroke.key.as_str() == "escape" {
                self.toggle_players(window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.history.is_some() {
            if event.keystroke.key.as_str() == "escape" {
                self.close_history(None, window, cx);
                cx.stop_propagation();
            }
            return;
        }
        if self.review.is_some() {
            if event.keystroke.key.as_str() == "escape" {
                self.finish_review(None, window, cx);
                cx.stop_propagation();
            }
            return;
        }
        let field = self.field.read(cx);
        let search = self.search.read(cx);
        if field.composing() || search.composing() {
            return;
        }
        let editing = field.focus_handle(cx).is_focused(window);
        let searching = search.focus_handle(cx).is_focused(window);
        let key = event.keystroke.key.as_str();
        if key == "escape" && searching {
            self.clear_search(window, cx);
            window.focus(&self.focus, cx);
        } else if key == "escape" && self.kind_picker.is_some() {
            self.kind_picker = None;
            cx.notify();
        } else if key == "escape" && self.pending_rewatch.is_some() {
            self.act(Command::DismissRewatch, window, cx);
        } else if key == "escape" && self.edit.is_some() {
            self.act(Command::Cancel, window, cx);
        } else if key == "enter" && editing && self.edit.is_some() {
            self.save(window, cx);
        } else if key == "enter" && searching {
            window.focus(&self.focus, cx);
        } else if !editing
            && !searching
            && !event.keystroke.modifiers.modified()
            && matches!(key, "up" | "down" | "home" | "end")
        {
            let delta = match key {
                "up" => -1,
                "down" => 1,
                "home" => isize::MIN,
                _ => isize::MAX,
            };
            window.focus(&self.focus, cx);
            self.act(Command::Step(delta), window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }
}

fn run() -> Result<(), String> {
    let path = match parse_args(std::env::args_os().skip(1))? {
        Launch::Help => {
            println!("{USAGE}");
            return Ok(());
        }
        Launch::Library(Some(path)) => path,
        Launch::Library(None) => miru_core::default_db_path().map_err(|e| e.to_string())?,
    };
    let model = Model::open(&path)
        .map_err(|e| format!("Cannot open the library: {e}. Use --db to choose another file."))?;
    gpui_platform::application().run(move |cx| {
        bindings(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1180.), px(766.)), cx)),
            window_min_size: Some(size(px(720.), px(484.))),
            app_id: Some("MiruSync".to_string()),
            ..Default::default()
        };
        if let Some(titlebar) = options.titlebar.as_mut() {
            titlebar.title = Some("MiruSync".into());
        }
        let opening = cx.open_window(options, move |window, cx| {
            cx.new(|cx| Desktop::new(model, &path, window, cx))
        });
        cx.spawn(async move |cx| match opening.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(e) => {
                eprintln!("MiruSync could not open a native window: {e}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
    Ok(())
}

fn main() {
    if let Err(problem) = run() {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;

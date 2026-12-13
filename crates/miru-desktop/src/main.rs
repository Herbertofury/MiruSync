#![forbid(unsafe_code)]

mod changes;
mod input;
mod model;
mod view;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, KeyBinding, Window, WindowBounds, WindowOptions,
    actions, prelude::*, px, size,
};
use input::TextInput;
use model::{Edit, Filter, Launch, Model, USAGE, clock, parse_args, title_with_numbers};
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
    [NewTitle, Search, Refresh, NextFocus, PrevFocus, Close]
);

fn bindings(cx: &mut App) {
    input::bindings(cx);
    cx.bind_keys([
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
}

struct Desktop {
    model: Model,
    focus: FocusHandle,
    search: Entity<TextInput>,
    field: Entity<TextInput>,
    edit: Option<Edit>,
    notice: Option<String>,
    error: Option<String>,
    _watch: Option<notify::RecommendedWatcher>,
    live: bool,
}

impl Desktop {
    fn new(model: Model, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let search = cx.new(|cx| TextInput::new(SEARCH, cx));
        let field = cx.new(|cx| TextInput::new(Edit::Add.placeholder(), cx));
        cx.observe(&search, |this, search, cx| {
            let text = search.read(cx).text();
            if this.model.query != text {
                this.model.query = text.to_owned();
                this.model.refilter();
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
        };
        if this.model.data.titles.is_empty() {
            this.begin(Edit::Add, window, cx);
        } else {
            window.focus(&this.focus, cx);
        }
        this
    }

    fn refresh(&mut self, explicit: bool, cx: &mut Context<Self>) {
        match self.model.refresh() {
            Ok(changed) => {
                if explicit {
                    self.error = None;
                    self.notice = Some("Library refreshed".to_string());
                }
                if changed || explicit {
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
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.edit else { return };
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
                window.focus(&self.focus, cx);
            }
            Err(problem) => {
                self.error = Some(problem);
                window.focus(&self.field.focus_handle(cx), cx);
            }
        }
        cx.notify();
    }

    fn act(&mut self, cmd: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        self.notice = None;
        let result = match cmd {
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
            Command::Pause => self.model.toggle_pause(),
            Command::Star(id, yes) => self.model.set_favorite(id, yes),
            Command::Watched(id, yes) => self.model.set_watched(id, yes),
        };
        if let Err(e) = result {
            self.error = Some(e.to_string());
        }
        cx.notify();
    }

    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
        } else if key == "escape" && self.edit.is_some() {
            self.act(Command::Cancel, window, cx);
        } else if key == "enter" && editing && self.edit.is_some() {
            self.save(window, cx);
        } else if key == "enter" && searching {
            window.focus(&self.focus, cx);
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

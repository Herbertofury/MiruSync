//! On-demand public website surface. No API client, credentials, sync queue,
//! history writer or library reference is passed to the browser.
mod link;
#[cfg(all(test, target_os = "linux"))]
mod tests;
#[cfg(all(windows, any(target_env = "msvc", test)))]
mod webview;

use crate::{Context, Desktop, Entity, FocusHandle, Focusable, TextInput, Window};
use async_channel::Sender;
use gpui::prelude::*;
use link::{Card, Link};
use std::collections::HashMap;

pub const NATIVE: bool = cfg!(all(windows, any(target_env = "msvc", test)));
pub const TOOLBAR: f32 = 82.;
const PROMPT: &str = "Paste a public SIMKL show, episode or movie URL";
const CHANGED: &str = "The selected title changed. Return to the library and check the card.";
pub const UNSUPPORTED: &str = "This build uses your system browser. In-app browsing requires the Windows build with Microsoft Edge WebView2.";

#[derive(Clone, Copy)]
pub enum Target {
    Card,
    Home,
}

#[derive(Clone, Copy)]
pub enum Nav {
    Back,
    Forward,
    Reload,
}

#[derive(Clone, Copy)]
pub enum Action {
    Open(Target),
    External(Target),
    Navigate(Nav),
    EditLink,
    ChoosePage,
    Forget,
    Close,
}

trait Child {
    /// Called only on an explicit "Use page" click. No browsing history,
    /// web content or website storage is needed.
    fn public_page(&self) -> Option<Link>;
    fn navigate(&self, command: Nav) -> Result<(), &'static str>;
    fn resize(&self, window: &Window) -> Result<(), &'static str>;
}

#[cfg(all(windows, any(target_env = "msvc", test)))]
use webview::open;

#[cfg(not(all(windows, any(target_env = "msvc", test))))]
fn open(_: &Window, _: &Link, _: Sender<&'static str>) -> Result<Box<dyn Child>, &'static str> {
    Err(UNSUPPORTED)
}

pub struct Page {
    pub target: Target,
    host: Box<dyn Child>,
    _bounds: gpui::Subscription,
    _alerts: gpui::Task<()>,
}

impl Page {
    fn attach(
        target: Target,
        host: Box<dyn Child>,
        receive: async_channel::Receiver<&'static str>,
        w: &mut Window,
        cx: &mut Context<Desktop>,
    ) -> Self {
        let bounds = cx.observe_window_bounds(w, |ui, w, cx| {
            if let Some(pane) = &mut ui.browse.pane
                && let Some(page) = &pane.page
                && let Err(reason) = page.host.resize(w)
            {
                pane.page = None;
                pane.message = Some(reason.into());
                cx.notify();
            }
        });
        // Event notifications contain no URL, document, cookie or account data.
        // This task and observer are cancelled when this specific page closes.
        let alerts = cx.spawn(async move |weak, cx| {
            while let Ok(message) = receive.recv().await {
                if weak
                    .update(cx, |ui, cx| {
                        if let Some(pane) = &mut ui.browse.pane {
                            pane.message = Some(message.into());
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            target,
            host,
            _bounds: bounds,
            _alerts: alerts,
        }
    }
}

pub struct Pane {
    pub card: Option<Card>,
    pub input: Entity<TextInput>,
    pub message: Option<gpui::SharedString>,
    pub page: Option<Page>,
    // Retain only a reference to the current field value, not a URL history.
    requested_input: Option<gpui::SharedString>,
    return_focus: Option<FocusHandle>,
    _changes: gpui::Subscription,
}

#[derive(Default)]
pub struct Browse {
    pub pane: Option<Pane>,
    // Deliberately session-only. Never guess a binding from a similar title,
    // carry it to another episode, serialize it into the DB or enqueue it.
    links: HashMap<i64, (Card, Link)>,
}

impl Browse {
    pub fn previous(&self, card: &Card) -> Option<&str> {
        self.links
            .get(&card.id)
            .filter(|(saved, _)| saved == card)
            .map(|(_, link)| link.as_str())
    }
}

impl Card {
    // A tracker or a second window can change the selected episode while a
    // form or browser is open. Check the underlying record on both paths.
    fn resolve_current(&self, model: &crate::Model, input: &str) -> Result<Link, String> {
        let record = model.shared_library().get(self.id).map_err(|_| CHANGED)?;
        if model.selected != Some(self.id) || Card::from(&record) != *self {
            return Err(CHANGED.into());
        }
        self.resolve(input)
    }
}

impl Desktop {
    pub fn open_browse(&mut self, id: Option<i64>, w: &mut Window, cx: &mut Context<Self>) {
        if self.browse.pane.is_some()
            || self.history.is_some()
            || self.players.show
            || self.review.is_some()
            || self.picker_pending
            || id != self.model.selected
        {
            return;
        }
        let card = self.model.selected().map(Card::from);
        let initial = card
            .as_ref()
            .and_then(|c| self.browse.previous(c))
            .unwrap_or_default();
        let return_focus = w.focused(cx);
        let input = cx.new(|cx| {
            let mut field = TextInput::new(PROMPT, cx);
            field.set(initial.to_owned(), PROMPT, w, cx);
            field
        });
        let changes = cx.observe(&input, |ui, field, cx| {
            if let Some(pane) = &mut ui.browse.pane {
                // GPUI also notifies for caret movement, selection and focus.
                // Preserve the launch diagnostic until the URL actually changes.
                if pane.page.is_none()
                    && pane.requested_input.as_deref() != Some(field.read(cx).text())
                {
                    pane.message = None;
                    pane.requested_input = None;
                }
                cx.notify();
            }
        });
        if card.is_some() {
            input.update(cx, |field, cx| field.focus_and_select(w, cx));
        } else {
            w.focus(&self.focus, cx);
        }
        self.browse.pane = Some(Pane {
            card,
            input,
            message: None,
            requested_input: None,
            page: None,
            return_focus,
            _changes: changes,
        });
        cx.notify();
    }

    pub fn close_browse(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(mut pane) = self.browse.pane.take() {
            let prior = pane.return_focus.take();
            drop(pane); // release the child HWND, event receiver and resize observer now
            let focus = if self.edit.is_some() {
                self.field.focus_handle(cx)
            } else if prior.as_ref() == Some(&self.search.focus_handle(cx)) {
                self.search.focus_handle(cx)
            } else {
                self.focus.clone()
            };
            w.focus(&focus, cx);
            cx.notify();
        }
    }

    fn browse_target(&self, target: Target, cx: &Context<Self>) -> Result<Link, String> {
        match target {
            Target::Home => Ok(Link::home()),
            Target::Card => {
                let pane = self.browse.pane.as_ref().ok_or(CHANGED)?;
                let card = pane.card.as_ref().ok_or(CHANGED)?;
                card.resolve_current(&self.model, pane.input.read(cx).text())
            }
        }
    }

    pub fn browse_action(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        self.browse_with(action, w, cx, open)
    }

    fn browse_with(
        &mut self,
        action: Action,
        w: &mut Window,
        cx: &mut Context<Self>,
        create: impl FnOnce(
            &Window,
            &Link,
            Sender<&'static str>,
        ) -> Result<Box<dyn Child>, &'static str>,
    ) {
        let Some(pane) = self.browse.pane.as_mut() else {
            return;
        };
        pane.message = None;
        match action {
            Action::Close => return self.close_browse(w, cx),
            Action::ChoosePage => {
                if let (Some(card), Some(page)) = (&pane.card, &pane.page) {
                    let selected = page
                        .host
                        .public_page()
                        .ok_or_else(|| {
                            "Open a public SIMKL series, movie or episode page first.".into()
                        })
                        .and_then(|url| card.resolve_current(&self.model, url.as_str()));
                    match selected {
                        Ok(link) => {
                            // Only stage a new link. The user reviews the show
                            // and coordinates before explicitly opening it.
                            pane.page = None;
                            pane.input.update(cx, |field, cx| {
                                field.set(link.as_str().to_owned(), PROMPT, w, cx);
                                field.focus_and_select(w, cx);
                            });
                        }
                        Err(reason) => pane.message = Some(reason.into()),
                    }
                }
            }
            Action::Forget => {
                if let Some(card) = &pane.card {
                    self.browse.links.remove(&card.id);
                    pane.input.update(cx, |field, cx| {
                        field.set("", PROMPT, w, cx);
                        field.focus_and_select(w, cx);
                    });
                }
            }
            Action::EditLink => {
                pane.page = None;
                if pane.card.is_some() {
                    pane.input
                        .update(cx, |input, cx| input.focus_and_select(w, cx));
                } else {
                    w.focus(&self.focus, cx);
                }
            }
            Action::Navigate(command) => {
                if let Some(page) = &pane.page {
                    pane.message = page.host.navigate(command).err().map(Into::into);
                }
            }
            Action::Open(target) | Action::External(target) => {
                if pane.input.read(cx).composing()
                    || (pane.page.is_some() && matches!(action, Action::Open(_)))
                {
                    return;
                }
                pane.requested_input = Some(pane.input.read(cx).text_snapshot());
                let requested = self.browse_target(target, cx);
                let Some(pane) = self.browse.pane.as_mut() else {
                    return;
                };
                match requested {
                    Err(reason) => pane.message = Some(reason.into()),
                    Ok(link) => {
                        if let (Target::Card, Some(card)) = (target, &pane.card) {
                            self.browse
                                .links
                                .insert(card.id, (card.clone(), link.clone()));
                        }
                        if matches!(action, Action::External(_)) {
                            // Never turn a WebView error into an automatic OS launch.
                            cx.open_url(link.as_str());
                            pane.message =
                                Some("Sent the original link to your system browser.".into());
                        } else {
                            let (send, receive) = async_channel::bounded(1);
                            match create(w, &link, send) {
                                Ok(host) => {
                                    w.focus(&self.focus, cx);
                                    pane.page = Some(Page::attach(target, host, receive, w, cx));
                                }
                                Err(reason) => pane.message = Some(reason.into()),
                            }
                        }
                    }
                }
            }
        }
        cx.notify();
    }

    pub fn browse_key(&mut self, key: &gpui::Keystroke, w: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = &self.browse.pane else {
            return;
        };
        if pane.input.read(cx).composing() {
            return;
        }
        match key.key.as_str() {
            "escape" => self.close_browse(w, cx),
            "enter"
                if NATIVE
                    && pane.page.is_none()
                    && pane.card.is_some()
                    && pane.input.focus_handle(cx).is_focused(w)
                    && !key.modifiers.modified() =>
            {
                self.browse_action(Action::Open(Target::Card), w, cx)
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod platform_tests {
    use super::*;
    use crate::{Command, Edit, Model};
    use std::path::Path;

    // The test platform captures OS handoffs; this cannot open a real browser.
    #[test]
    fn failed_child_never_falls_through_to_a_system_browser_without_a_second_click() {
        let mut cx = gpui::TestAppContext::single();
        cx.skip_drawing();
        let path = Path::new(":memory:");
        let mut model = Model::open(path).unwrap();
        model
            .save(Edit::Add, "The Walking Dead (2010) S01E04")
            .unwrap();
        let selected = model.selected;
        let window = cx.add_window(|w, cx| Desktop::new(model, path, w, cx));
        window
            .update(&mut cx, |ui, w, cx| {
                ui.act(Command::OpenBrowse(selected), w, cx);
                let pane = ui.browse.pane.as_ref().unwrap();
                pane.input.update(cx, |input, cx| {
                    input.set("https://simkl.com/tv/2090/the-walking-dead", PROMPT, w, cx)
                });
                ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                    Err("No runtime")
                });
                assert_eq!(
                    ui.browse.pane.as_ref().unwrap().message.as_deref(),
                    Some("No runtime")
                );
                assert!(ui.browse.pane.as_ref().unwrap().page.is_none());
            })
            .unwrap();
        assert!(cx.opened_url().is_none());
        window
            .update(&mut cx, |ui, w, cx| {
                // A notification queued by pasting in the same turn as the
                // launch must not erase the more recent launch failure.
                assert_eq!(
                    ui.browse.pane.as_ref().unwrap().message.as_deref(),
                    Some("No runtime")
                );
                ui.act(Command::Browse(Action::External(Target::Card)), w, cx);
                assert!(ui.model.events_since(0).unwrap().is_empty());
                assert!(!ui.model.selected().unwrap().watched);
            })
            .unwrap();
        assert_eq!(
            cx.opened_url().as_deref(),
            Some("https://simkl.com/tv/2090/the-walking-dead/season-1/episode-4")
        );
    }

    #[test]
    fn runtime_warning_survives_selection_and_clears_on_link_edit() {
        let mut cx = gpui::TestAppContext::single();
        cx.skip_drawing();
        let path = Path::new(":memory:");
        let mut model = Model::open(path).unwrap();
        model.save(Edit::Add, "Moon Show E12").unwrap();
        let selected = model.selected;
        let window = cx.add_window(|w, cx| Desktop::new(model, path, w, cx));
        let input = window
            .update(&mut cx, |ui, w, cx| {
                ui.act(Command::OpenBrowse(selected), w, cx);
                let input = ui.browse.pane.as_ref().unwrap().input.clone();
                input.update(cx, |field, cx| {
                    field.set("https://simkl.com/anime/123/moon-show", PROMPT, w, cx)
                });
                input
            })
            .unwrap();
        window
            .update(&mut cx, |ui, w, cx| {
                ui.browse_with(Action::Open(Target::Card), w, cx, |_, _, _| {
                    Err("Runtime unavailable")
                });
            })
            .unwrap();
        window
            .update(&mut cx, |ui, w, cx| {
                assert_eq!(
                    ui.browse.pane.as_ref().unwrap().message.as_deref(),
                    Some("Runtime unavailable")
                );
                input.update(cx, |field, cx| field.focus_and_select(w, cx));
            })
            .unwrap();
        window
            .update(&mut cx, |ui, w, cx| {
                assert_eq!(
                    ui.browse.pane.as_ref().unwrap().message.as_deref(),
                    Some("Runtime unavailable")
                );
                input.update(cx, |field, cx| {
                    field.set(
                        "https://simkl.com/anime/123/moon-show/episode-3",
                        PROMPT,
                        w,
                        cx,
                    )
                });
            })
            .unwrap();
        window
            .update(&mut cx, |ui, _, cx| {
                assert!(ui.browse.pane.as_ref().unwrap().message.is_none());
                assert!(ui.browse_target(Target::Card, cx).is_err());
                assert!(ui.model.events_since(0).unwrap().is_empty());
            })
            .unwrap();
        assert!(cx.opened_url().is_none());
    }
}

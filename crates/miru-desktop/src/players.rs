//! UI lifecycle for temporary, explicit Windows session subscriptions.
use super::*;
use crate::monitor::{Monitor, Update};
use async_channel::Receiver;

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Phase {
    #[default]
    Off,
    Looking,
    Starting,
    Active,
    Stopping,
}

#[derive(Default)]
pub struct Players {
    pub show: bool,
    pub phase: Phase,
    pub found: Option<Vec<(String, bool)>>,
    request: u64,
    monitor: Option<Monitor>,
    closing: bool,
}

impl Players {
    pub fn active(&self) -> bool {
        self.monitor.is_some()
    }
    pub fn selected(&self) -> impl Iterator<Item = &str> {
        self.found
            .iter()
            .flatten()
            .filter(|(_, selected)| *selected)
            .map(|(id, _)| id.as_str())
    }

    fn accept_results(&mut self, token: u64, ids: Vec<String>) -> bool {
        if !self.show || self.phase != Phase::Looking || self.request != token {
            return false;
        }
        let mut ids = ids;
        ids.sort_unstable();
        ids.dedup();
        self.found = Some(ids.into_iter().map(|id| (id, false)).collect());
        self.phase = Phase::Off;
        true
    }

    pub fn stop(&mut self) {
        if let Some(worker) = &self.monitor {
            self.phase = Phase::Stopping;
            worker.stop();
        }
    }

    fn finish(&mut self) {
        self.monitor = None;
        self.phase = Phase::Off;
        self.found = None;
    }
}

impl Desktop {
    pub fn wire_shutdown(window: &Window, cx: &Context<Self>) {
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            weak.update(cx, |ui, cx| ui.request_close(cx))
                .unwrap_or(true)
        });
        cx.on_app_quit(|ui, _| {
            ui.browse.pane = None;
            ui.players.stop();
            let done = ui.players.monitor.as_ref().map(Monitor::completion);
            async move {
                if let Some(done) = done {
                    let _ = done.recv().await;
                }
            }
        })
        .detach();
    }

    fn request_close(&mut self, cx: &mut Context<Self>) -> bool {
        self.browse.pane = None;
        if !self.players.active() {
            return true;
        }
        self.players.closing = true;
        self.players.stop();
        cx.notify();
        false
    }

    pub fn quit(&mut self, cx: &mut Context<Self>) {
        if self.request_close(cx) {
            cx.quit();
        }
    }

    pub fn toggle_players(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.review.is_some() || self.history.is_some() || self.picker_pending {
            return;
        }
        self.players.show = !self.players.show;
        self.error = None;
        self.notice = None;
        if !self.players.show && !self.players.active() {
            self.players.finish();
            self.players.request = self.players.request.wrapping_add(1);
        }
        if !self.players.show && self.edit.is_some() {
            w.focus(&self.field.focus_handle(cx), cx);
        } else {
            w.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub fn find_players(&mut self, cx: &mut Context<Self>) {
        if !self.players.show || self.players.phase != Phase::Off {
            return;
        }
        self.players.phase = Phase::Looking;
        self.players.request = self.players.request.wrapping_add(1);
        self.players.found = None;
        let token = self.players.request;
        let job = cx
            .background_executor()
            .spawn(async { miru_detection::players() });
        cx.spawn(async move |ui, cx| {
            let result = job.await;
            let _ = ui.update(cx, |ui, cx| {
                match result {
                    Ok(ids) => {
                        ui.players.accept_results(token, ids);
                    }
                    Err(e) if ui.players.accept_results(token, vec![]) => {
                        ui.players.found = None;
                        ui.error = Some(e.to_string());
                    }
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn player_choice(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.players.show
            && self.players.phase == Phase::Off
            && let Some((_, selected)) = self
                .players
                .found
                .as_mut()
                .and_then(|ids| ids.get_mut(index))
        {
            *selected = !*selected;
            cx.notify();
        }
    }

    pub fn start_players(&mut self, cx: &mut Context<Self>) {
        if !self.players.show || self.players.phase != Phase::Off || self.players.closing {
            return;
        }
        let ids = self
            .players
            .selected()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return;
        }
        match Monitor::watch(ids, self.model.shared_library()) {
            Err(e) => self.error = Some(e),
            Ok((monitor, updates)) => self.listen_to_players(monitor, updates, cx),
        }
        cx.notify();
    }

    fn listen_to_players(
        &mut self,
        monitor: Monitor,
        updates: Receiver<Update>,
        cx: &mut Context<Self>,
    ) {
        self.players.phase = Phase::Starting;
        self.players.monitor = Some(monitor);
        cx.spawn(async move |ui, cx| {
            loop {
                let event = updates.recv().await.unwrap_or_else(|_| {
                    Update::Done(Err(
                        "The media observation worker closed unexpectedly.".into()
                    ))
                });
                let done = matches!(event, Update::Done(_));
                if ui.update(cx, |ui, cx| ui.player_update(event, cx)).is_err() || done {
                    break;
                }
            }
        })
        .detach();
    }

    fn player_update(&mut self, event: Update, cx: &mut Context<Self>) {
        match event {
            Update::Ready => {
                if self.players.phase == Phase::Starting {
                    self.players.phase = Phase::Active;
                }
                self.refresh(false, cx);
            }
            Update::Changed => {
                // Do not wait for OS notifications; those remain useful for
                // independent CLI writers and may be coalesced or unavailable.
                self.refresh(false, cx);
                return;
            }
            Update::Done(result) => {
                self.players.finish();
                self.refresh(false, cx);
                if let Err(e) = result {
                    self.error = Some(e);
                } else {
                    self.notice = Some("Player tracking stopped".into());
                }
                if self.players.closing {
                    cx.quit();
                    return;
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_never_preselects_ids_or_accepts_stale_results() {
        let mut players = Players {
            show: true,
            phase: Phase::Looking,
            request: 42,
            ..Default::default()
        };
        assert!(!players.accept_results(41, vec!["old".into()]));
        assert!(players.found.is_none());
        assert!(players.accept_results(42, vec!["VLC".into(), "vlc".into(), "VLC".into()]));
        assert_eq!(players.found.as_ref().unwrap().len(), 2);
        assert_eq!(players.selected().count(), 0);
        assert!(!players.active());
        players.found.as_mut().unwrap()[0].1 = true;
        assert_eq!(players.selected().collect::<Vec<_>>(), vec!["VLC"]);
        players.finish();
        assert_eq!(players.selected().count(), 0);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod native {
    use super::*;
    use gpui::HeadlessAppContext;
    use std::sync::Arc;

    #[test]
    fn application_pause_detaches_selected_players_without_automatic_resume() {
        let mut cx = HeadlessAppContext::new(Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new(
            "DejaVu Sans",
        )));
        cx.update(bindings);
        let path = Path::new(":memory:");
        let model = Model::open(path).unwrap();
        let (monitor, updates) =
            Monitor::start(vec!["A".into()], model.shared_library(), |_, _| Ok(())).unwrap();
        let done = monitor.completion();
        let window = cx
            .open_window(size(px(720.), px(484.)), |w, cx| {
                cx.new(|cx| Desktop::new(model, path, w, cx))
            })
            .unwrap();
        window
            .update(&mut cx, |ui, w, cx| {
                ui.listen_to_players(monitor, updates, cx);
                ui.act(Command::Pause, w, cx);
                assert!(ui.model.data.paused);
                assert_eq!(ui.players.phase, Phase::Stopping);
            })
            .unwrap();
        done.recv_blocking().unwrap();
        cx.run_until_parked();
        window
            .update(&mut cx, |ui, w, cx| {
                assert_eq!(ui.players.phase, Phase::Off);
                assert!(!ui.players.active());
                ui.act(Command::Pause, w, cx);
                assert!(!ui.model.data.paused);
                assert!(!ui.players.active());
            })
            .unwrap();
    }
}

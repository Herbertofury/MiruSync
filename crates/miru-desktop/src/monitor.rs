//! User-scoped media session observation. No discovery at launch, no player
//! preference on disk, no UI-thread waits for WinRT, callbacks or worker joins.
use async_channel::{Receiver, Sender, unbounded};
use miru_core::{Library, Observation, Playback};
use miru_detection::{Error, Policy};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

type Sample = Result<Observation, Error>;
type Callback = Box<dyn FnMut(Sample) + Send>;
enum Input {
    Sample(Sample),
    Stop,
}

#[derive(Debug)]
pub enum Update {
    Ready,
    Changed,
    Done(Result<(), String>),
}

pub struct Monitor {
    cancel: Arc<AtomicBool>,
    input: mpsc::Sender<Input>,
    done: Receiver<()>,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Monitor {
    pub fn watch(
        ids: Vec<String>,
        library: Arc<Library>,
    ) -> Result<(Self, Receiver<Update>), String> {
        Self::start(ids, library, miru_detection::watch)
    }

    pub fn stop(&self) {
        if !self.cancel.swap(true, Ordering::SeqCst) {
            let _ = self.input.send(Input::Stop);
        }
    }

    pub fn completion(&self) -> Receiver<()> {
        self.done.clone()
    }

    pub(super) fn start<T>(
        ids: Vec<String>,
        library: Arc<Library>,
        start: impl FnOnce(Policy, Callback) -> Result<T, Error> + Send + 'static,
    ) -> Result<(Self, Receiver<Update>), String> {
        let policy = Policy::selected(ids.clone());
        if ids.is_empty() || !ids.iter().all(|id| policy.allows(id)) {
            return Err(Error::Disabled.to_string());
        }
        if library.paused().map_err(|e| e.to_string())? {
            return Err("Resume tracking before starting a player.".into());
        }
        let (input, rx) = mpsc::channel();
        let (ui, updates) = unbounded();
        let (closed, done) = unbounded();
        let cancel = Arc::new(AtomicBool::new(false));
        let handle = Self {
            cancel: cancel.clone(),
            input: input.clone(),
            done,
        };
        std::thread::Builder::new()
            .name("miru-desktop-players".into())
            .spawn(move || {
                let result = (|| {
                    if cancel.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    let watcher = start(
                        policy.clone(),
                        Box::new(move |sample| {
                            let _ = input.send(Input::Sample(sample));
                        }),
                    )
                    .map_err(|e| e.to_string())?;
                    if !cancel.load(Ordering::SeqCst) {
                        let _ = ui.try_send(Update::Ready);
                    }
                    let result = process(&rx, &ui, &library, &policy, &cancel);
                    // Unregister off the GUI thread. Only terminal notices remain
                    // authorized once the user has requested Stop.
                    drop(watcher);
                    for message in rx.try_iter() {
                        if let Input::Sample(Ok(item)) = message
                            && item.state == Playback::Stopped
                            && allowed(&item, &policy)
                        {
                            library.observe(&item).map_err(|e| e.to_string())?;
                        }
                    }
                    result
                })();
                let _ = ui.try_send(Update::Done(result));
                let _ = closed.try_send(());
            })
            .map_err(|_| Error::Thread.to_string())?;
        Ok((handle, updates))
    }
}

fn allowed(item: &Observation, policy: &Policy) -> bool {
    item.source
        .strip_prefix("gsmtc:")
        .is_some_and(|id| policy.allows(id))
}

fn process(
    rx: &mpsc::Receiver<Input>,
    ui: &Sender<Update>,
    library: &Library,
    policy: &Policy,
    cancel: &AtomicBool,
) -> Result<(), String> {
    while !cancel.load(Ordering::SeqCst) {
        let Ok(Input::Sample(sample)) = rx.recv() else {
            break;
        };
        let item = sample.map_err(|e| e.to_string())?;
        if !allowed(&item, policy) {
            continue;
        }
        if cancel.load(Ordering::SeqCst) && item.state != Playback::Stopped {
            break;
        }
        let saved = library.observe(&item).map_err(|e| e.to_string())?;
        if saved.is_some() && ui.is_empty() {
            let _ = ui.try_send(Update::Changed);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru_core::Action;
    use std::time::Duration;

    fn sample(id: &str, title: &str, at_ms: i64, position_ms: u64) -> Observation {
        Observation {
            source: format!("gsmtc:{id}"),
            session: format!("session-{id}"),
            title: title.into(),
            position_ms,
            duration_ms: 10_000,
            at_ms,
            state: Playback::Playing,
            ..Default::default()
        }
    }
    struct FakePlayer {
        send: Callback,
        owner: std::thread::ThreadId,
        ended: mpsc::Sender<()>,
    }
    impl Drop for FakePlayer {
        fn drop(&mut self) {
            assert_eq!(self.owner, std::thread::current().id());
            // The worker must discard nonterminal input during teardown.
            (self.send)(Ok(sample("VLC", "Queued after stop", 8_000, 0)));
            let mut stop = sample("VLC", "Aster S01E04", 8_001, 6_000);
            stop.state = Playback::Stopped;
            (self.send)(Ok(stop));
            self.ended.send(()).unwrap();
        }
    }

    #[test]
    fn explicit_selection_tracks_only_exact_sources_and_drains_stop_on_worker() {
        let db = Arc::new(Library::memory().unwrap());
        let caller = std::thread::current().id();
        let (done, ended) = mpsc::channel();
        let (monitor, updates) =
            Monitor::start(vec!["VLC".into()], db.clone(), move |policy, mut send| {
                let owner = std::thread::current().id();
                assert_ne!(caller, owner);
                assert!(
                    !policy.allows("vlc") && !policy.allows("VLC-beta") && policy.allows("VLC")
                );
                send(Ok(sample("VLC-beta", "Ignored", 1_000, 0)));
                send(Ok(sample("VLC", "Aster S01E04", 1_000, 0)));
                send(Ok(sample("VLC", "Aster S01E04", 7_000, 6_000)));
                Ok(FakePlayer {
                    send,
                    owner,
                    ended: done,
                })
            })
            .unwrap();
        let start = std::time::Instant::now();
        while !db.list().unwrap().iter().any(|e| e.watched) {
            assert!(start.elapsed() < Duration::from_secs(4));
            std::thread::yield_now();
        }
        let completion = monitor.completion();
        monitor.stop();
        monitor.stop();
        ended.recv_timeout(Duration::from_secs(4)).unwrap();
        completion.recv_blocking().unwrap();
        let mut events = Vec::new();
        while let Ok(event) = updates.try_recv() {
            events.push(event);
        }
        assert!(matches!(events.first(), Some(Update::Ready)));
        assert!(matches!(events.last(), Some(Update::Done(Ok(())))));
        let entries = db.list().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[0].playing && entries[0].watched);
        assert_eq!(entries[0].viewed_ms, 6_000);
        assert_eq!(
            db.events(0)
                .unwrap()
                .iter()
                .map(|e| e.action)
                .collect::<Vec<_>>(),
            [Action::Watching, Action::Watched]
        );
    }

    #[test]
    fn invalid_selection_and_global_pause_never_touch_discovery_or_observation() {
        let db = Arc::new(Library::memory().unwrap());
        for ids in [
            vec![],
            vec!["".into()],
            vec!["VLC".into(), "https://invalid".into()],
        ] {
            assert!(
                Monitor::start::<()>(ids, db.clone(), |_, _| panic!("must not start")).is_err()
            );
        }
        db.set_paused(true).unwrap();
        assert!(
            Monitor::start::<()>(vec!["VLC".into()], db.clone(), |_, _| panic!(
                "must not start"
            ))
            .is_err()
        );
    }

    #[test]
    fn startup_failure_never_reports_ready_and_handle_drop_stops_the_worker() {
        let db = Arc::new(Library::memory().unwrap());
        let (handle, updates) =
            Monitor::start::<()>(vec!["VLC".into()], db.clone(), |_, _| Err(Error::Timeout))
                .unwrap();
        handle.completion().recv_blocking().unwrap();
        assert!(matches!(updates.try_recv().unwrap(), Update::Done(Err(_))));
        let (handle, updates) = Monitor::start(vec!["VLC".into()], db, |_, _| Ok(())).unwrap();
        assert!(matches!(updates.recv_blocking().unwrap(), Update::Ready));
        let done = handle.completion();
        drop(handle);
        done.recv_blocking().unwrap();
        assert!(matches!(updates.try_recv().unwrap(), Update::Done(Ok(()))));
    }
}

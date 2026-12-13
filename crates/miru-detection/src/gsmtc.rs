//! Windows 10 1809+ System Media Transport Controls, read-only. All WinRT
//! objects live on a dedicated MTA thread. Event handlers only mark their
//! own session dirty and wake that thread; they never fetch metadata or block.
use super::gsmtc_gate::{MEDIA, Metadata, PLAYBACK, SlotTitle, TIMELINE, anime_genre, stale};
use super::session::{Session, now_ms, timeline};
use super::{Error, Policy, valid_id};
use miru_core::{Observation, Playback};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::{
    Foundation::{IAsyncOperation, TypedEventHandler},
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSession as Player,
            GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
        },
        MediaPlaybackType as MediaType,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::{Error as WinError, RuntimeType},
};

const CONFIRM: Duration = Duration::from_secs(5);
const ASYNC_TIMEOUT: Duration = Duration::from_secs(3);

impl From<WinError> for Error {
    fn from(error: WinError) -> Self {
        Self::System(error.code().0 as u32)
    }
}

/// Balance each successful initialization on the same thread, including
/// early returns during startup. The guard must not move to another thread.
struct Apartment(std::marker::PhantomData<*mut ()>);
impl Apartment {
    fn enter() -> Result<Self, Error> {
        // SAFETY: always called on a fresh, dedicated worker, never the UI STA.
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self(std::marker::PhantomData))
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: enter succeeded on this thread and all WinRT objects have dropped.
        unsafe { RoUninitialize() };
    }
}

fn receive<T: RuntimeType + Send + 'static>(operation: IAsyncOperation<T>) -> Result<T, Error> {
    let (tx, rx) = mpsc::sync_channel(1);
    operation.when(move |result| {
        let _ = tx.send(result);
    })?;
    match rx.recv_timeout(ASYNC_TIMEOUT) {
        Ok(value) => Ok(value?),
        Err(_) => {
            let _ = operation.Cancel();
            Err(Error::Timeout)
        }
    }
}

fn enumerate(manager: &Manager) -> Result<Vec<Player>, Error> {
    let sessions = manager.GetSessions()?;
    (0..sessions.Size()?)
        .map(|i| Ok(sessions.GetAt(i)?))
        .collect()
}

fn app_id(player: &Player) -> Result<Option<String>, Error> {
    let id = player.SourceAppUserModelId()?.to_string_lossy();
    // Don't disclose path-like IDs as player names or silently broaden a
    // per-player rule to everything with the same executable basename.
    Ok(valid_id(&id).then_some(id))
}

/// Display player IDs, not media titles. This does not start tracking.
pub fn players() -> Result<Vec<String>, Error> {
    thread::Builder::new()
        .name("miru-discovery".into())
        .spawn(|| {
            let _apartment = Apartment::enter()?;
            let manager = receive(Manager::RequestAsync()?)?;
            let mut ids = Vec::new();
            for player in enumerate(&manager)? {
                if let Some(id) = app_id(&player)? {
                    ids.push(id);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            Ok(ids)
        })
        .map_err(|_| Error::Thread)?
        .join()
        .map_err(|_| Error::Thread)?
}

/// Owns the native worker and its subscriptions.
#[must_use = "dropping the watcher stops playback observation"]
pub struct Watcher {
    stopped: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    wake: mpsc::SyncSender<()>,
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = self.wake.try_send(());
            // A caller may drop its own watcher from its delivery callback.
            if worker.thread().id() != thread::current().id() {
                let _ = worker.join();
            }
        }
    }
}

pub(super) fn start(
    policy: Policy,
    mut notify: impl FnMut(Result<Observation, Error>) + Send + 'static,
) -> Result<Watcher, Error> {
    let stopped = Arc::new(AtomicBool::new(false));
    let stop = stopped.clone();
    let (ready, startup) = mpsc::sync_channel(1);
    // Dedicated wake channel: thread::park's token could be consumed by
    // another blocking operation (e.g. a metadata result or callback).
    let (wake, signals) = mpsc::sync_channel(1);
    let notifier = wake.clone();
    let worker = thread::Builder::new()
        .name("miru-gsmtc".into())
        .spawn(move || {
            let init = || -> Result<_, Error> {
                let apartment = Apartment::enter()?;
                let manager = receive(Manager::RequestAsync()?)?;
                let dirty = Arc::new(AtomicBool::new(true));
                let changed = dirty.clone();
                let worker = notifier.clone();
                let token = manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
                    changed.store(true, Ordering::Release);
                    let _ = worker.try_send(());
                    Ok(())
                }))?;
                Ok((
                    apartment,
                    Registry {
                        manager,
                        token,
                        dirty,
                        notifier,
                        signals,
                    },
                ))
            };
            let (_apartment, registry) = match init() {
                Ok(result) => result,
                Err(error) => {
                    let _ = ready.send(Err(error));
                    return;
                }
            };
            if ready.send(Ok(())).is_ok() {
                registry.run(policy, &stop, &mut notify);
            }
        })
        .map_err(|_| Error::Thread)?;
    let watcher = Watcher {
        stopped,
        worker: Some(worker),
        wake,
    };
    startup.recv().map_err(|_| Error::Thread)??;
    Ok(watcher)
}

struct Registry {
    manager: Manager,
    token: i64,
    dirty: Arc<AtomicBool>,
    notifier: mpsc::SyncSender<()>,
    signals: mpsc::Receiver<()>,
}
impl Drop for Registry {
    fn drop(&mut self) {
        let _ = self.manager.RemoveSessionsChanged(self.token);
    }
}

impl Registry {
    fn run(
        &self,
        policy: Policy,
        stop: &AtomicBool,
        emit: &mut impl FnMut(Result<Observation, Error>),
    ) {
        let mut slots: Vec<Slot> = Vec::new();
        let mut next = Instant::now() + CONFIRM;
        let mut retry = false;
        while !stop.load(Ordering::Acquire) {
            let due = Instant::now() >= next;
            if due {
                next = Instant::now() + CONFIRM;
            }
            if self.dirty.swap(false, Ordering::AcqRel) || (due && retry) {
                match enumerate(&self.manager) {
                    Ok(players) => {
                        retry = false;
                        slots.retain_mut(|slot| {
                            if players.contains(&slot.player) {
                                return true;
                            }
                            slot.session.stop(now_ms(), &mut |o| emit(Ok(o)));
                            false
                        });
                        for player in players {
                            if slots.iter().any(|slot| slot.player == player) {
                                continue;
                            }
                            match Slot::open(player, &policy, &self.notifier) {
                                Ok(Some(slot)) => slots.push(slot),
                                Ok(None) => (),
                                Err(error) => {
                                    emit(Err(error));
                                    retry = true;
                                }
                            }
                        }
                    }
                    Err(error) => {
                        // The old set is no longer authoritative. Never bridge the gap.
                        for slot in slots.drain(..) {
                            slot.close(emit);
                        }
                        emit(Err(error));
                        retry = true;
                    }
                }
            }
            let mut active = retry;
            for slot in &mut slots {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let flags = slot.flags.swap(0, Ordering::AcqRel);
                if slot
                    .name
                    .should_sample(flags, due, &slot.session, slot.retry)
                {
                    match slot.sample(flags & MEDIA != 0 || slot.retry) {
                        Ok(item) => {
                            slot.retry = false;
                            if stale(&slot.flags, stop) {
                                continue;
                            }
                            if let Some(item) = item {
                                slot.session.push(item, &mut |o| emit(Ok(o)));
                            } else {
                                slot.session.stop(now_ms(), &mut |o| emit(Ok(o)));
                            }
                        }
                        Err(error) => {
                            slot.session.stop(now_ms(), &mut |o| emit(Ok(o)));
                            if !slot.retry {
                                emit(Err(error));
                            }
                            slot.retry = true;
                        }
                    }
                }
                active |= slot.name.active(&slot.session, slot.retry);
            }
            if stop.load(Ordering::Acquire) {
                break;
            }
            if active {
                let _ = self
                    .signals
                    .recv_timeout(next.saturating_duration_since(Instant::now()));
            } else {
                let _ = self.signals.recv();
            }
        }
        for slot in slots {
            slot.close(emit);
        }
    }
}

struct Slot {
    player: Player,
    source: String,
    name: SlotTitle,
    session: Session,
    flags: Arc<AtomicU8>,
    retry: bool,
    media: Option<i64>,
    playback: Option<i64>,
    timeline: Option<i64>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(token) = self.timeline {
            let _ = self.player.RemoveTimelinePropertiesChanged(token);
        }
        if let Some(token) = self.playback {
            let _ = self.player.RemovePlaybackInfoChanged(token);
        }
        if let Some(token) = self.media {
            let _ = self.player.RemoveMediaPropertiesChanged(token);
        }
    }
}

fn handler<T: RuntimeType + 'static>(
    flags: &Arc<AtomicU8>,
    event: u8,
    wake: &mpsc::SyncSender<()>,
) -> TypedEventHandler<Player, T> {
    let flags = flags.clone();
    let worker = wake.clone();
    TypedEventHandler::new(move |_, _| {
        flags.fetch_or(event, Ordering::Release);
        let _ = worker.try_send(());
        Ok(())
    })
}

impl Slot {
    fn open(
        player: Player,
        policy: &Policy,
        wake: &mpsc::SyncSender<()>,
    ) -> Result<Option<Self>, Error> {
        let Some(id) = app_id(&player)?.filter(|id| policy.allows(id)) else {
            return Ok(None);
        };
        // Install only after the exact app ID passes the privacy policy. Each
        // registration is owned immediately, so partial failures are cleaned up.
        let mut slot = Self {
            player,
            source: format!("gsmtc:{id}"),
            name: SlotTitle::default(),
            session: Session::default(),
            flags: Arc::new(AtomicU8::new(MEDIA)),
            retry: false,
            media: None,
            playback: None,
            timeline: None,
        };
        slot.media = Some(slot.player.MediaPropertiesChanged(&handler(
            &slot.flags,
            MEDIA,
            wake,
        ))?);
        slot.playback = Some(slot.player.PlaybackInfoChanged(&handler(
            &slot.flags,
            PLAYBACK,
            wake,
        ))?);
        slot.timeline = Some(slot.player.TimelinePropertiesChanged(&handler(
            &slot.flags,
            TIMELINE,
            wake,
        ))?);
        Ok(Some(slot))
    }

    fn sample(&mut self, refresh: bool) -> Result<Option<Observation>, Error> {
        if refresh {
            self.name = SlotTitle::Idle;
        }
        let info = self.player.GetPlaybackInfo()?;
        let mut state = match info.PlaybackStatus()? {
            Status::Playing => Playback::Playing,
            Status::Paused => Playback::Paused,
            Status::Changing => Playback::Buffering,
            Status::Stopped => Playback::Stopped,
            _ => {
                self.name = SlotTitle::Idle;
                return Ok(None);
            }
        };
        if matches!(
            info.PlaybackType().and_then(|p| p.Value()),
            Ok(MediaType::Music | MediaType::Image)
        ) {
            self.name = SlotTitle::Idle;
            return Ok(None);
        }
        let Some(track) = self.name.resolve(state, || {
            let props = receive(self.player.TryGetMediaPropertiesAsync()?)?;
            if matches!(
                props.PlaybackType().and_then(|p| p.Value()),
                Ok(MediaType::Music | MediaType::Image)
            ) {
                return Ok(None);
            }
            // Optional metadata must not discard an otherwise usable title.
            let title = props.Title()?.to_string_lossy();
            let subtitle = props
                .Subtitle()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            let anime = props.Genres().is_ok_and(|genres| {
                (0..genres.Size().unwrap_or_default()).any(|i| {
                    genres
                        .GetAt(i)
                        .is_ok_and(|s| anime_genre(&s.to_string_lossy()))
                })
            });
            Ok(Some(Metadata {
                title,
                subtitle,
                anime,
            }))
        })?
        else {
            return Ok(None);
        };
        let (position_ms, duration_ms) = match self.player.GetTimelineProperties() {
            Ok(t) => timeline(
                t.StartTime()?.duration,
                t.Position()?.duration,
                t.EndTime()?.duration,
                10_000,
            ),
            Err(_) => (0, 0),
        };
        if state == Playback::Stopped {
            self.name = SlotTitle::Idle;
            if duration_ms != 0 && position_ms == duration_ms {
                // Credit only an actual endpoint, under core's continuity
                // checks. A reset-to-zero stop never implies completion.
                state = Playback::Ended;
            }
        }
        Ok(Some(Observation {
            source: self.source.clone(),
            state,
            position_ms,
            duration_ms,
            rate: info.PlaybackRate().and_then(|p| p.Value()).unwrap_or(1.0),
            at_ms: now_ms(),
            ..track.observation()
        }))
    }

    fn close(mut self, emit: &mut impl FnMut(Result<Observation, Error>)) {
        self.session.stop(now_ms(), &mut |o| emit(Ok(o)));
    }
}

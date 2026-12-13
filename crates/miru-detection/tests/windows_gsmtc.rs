//! Opt-in system integration, never a simulated source of acceptance.
//! Run only on an isolated, otherwise empty Windows test desktop.
use std::error::Error;

type Check<T = ()> = Result<T, Box<dyn Error>>;

fn clip() -> Check<Vec<u8>> {
    let hex = include_str!("fixtures/two-squares.mp4.hex")
        .split_ascii_whitespace()
        .collect::<String>();
    if !hex.is_ascii() || !hex.len().is_multiple_of(2) {
        return Err("invalid clip encoding".into());
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| Ok(u8::from_str_radix(&hex[i..i + 2], 16)?))
        .collect()
}

#[test]
fn fixture_is_a_complete_local_mp4() -> Check {
    let data = clip()?;
    assert_eq!(&data[4..8], b"ftyp");
    let mut rest = data.as_slice();
    let mut atoms = Vec::new();
    while !rest.is_empty() {
        assert!(rest.len() >= 8);
        let len = u32::from_be_bytes(rest[..4].try_into()?) as usize;
        assert!((8..=rest.len()).contains(&len));
        atoms.push(&rest[4..8]);
        rest = &rest[len..];
    }
    assert!(atoms.contains(&b"moov".as_slice()) && atoms.contains(&b"mdat".as_slice()));
    assert!(data.windows(4).any(|tag| tag == b"avc1"));
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "real Windows playback; requires explicit opt-in on an isolated Windows desktop"]
fn real_windows_gsmtc() -> Check {
    native::run()
}

#[cfg(windows)]
mod native {
    use super::{Check, clip};
    use miru_core::{Action, Entry, Library, MediaKind, Observation, Playback};
    use miru_detection::{Policy, players, watch};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    };
    use std::time::{Duration, Instant};
    use windows::{
        Foundation::{TimeSpan, TypedEventHandler},
        Media::{
            Core::MediaSource,
            MediaPlaybackStatus as Status, MediaPlaybackType,
            Playback::{MediaPlaybackState as State, MediaPlayer},
            SystemMediaTransportControls as Controls,
            SystemMediaTransportControlsTimelineProperties as Timeline,
        },
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
        Win32::{
            System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
            UI::Shell::SetCurrentProcessExplicitAppUserModelID,
        },
        core::HSTRING,
    };

    const SERIES: &str = "星巡り MiruSync QA";
    const DURATION_MS: u64 = 16_000;

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: created only after successful RoInitialize on this thread.
            unsafe { RoUninitialize() }
        }
    }

    struct Publisher {
        player: MediaPlayer,
        controls: Controls,
        frames: Arc<AtomicUsize>,
        token: i64,
    }

    impl Drop for Publisher {
        fn drop(&mut self) {
            let _ = self.player.RemoveVideoFrameAvailable(self.token);
            let _ = self.controls.SetPlaybackStatus(Status::Closed);
            let _ = self.controls.SetIsEnabled(false);
            let _ = self.player.Close();
        }
    }

    impl Publisher {
        fn new() -> Check<Self> {
            let player = MediaPlayer::new()?;
            player.SetAutoPlay(false)?;
            player.SetIsMuted(true)?;
            // Manual SMTC on our own player only; no playback controls are
            // sent to a global session. Frame server mode needs no display UI.
            let controls = player.SystemMediaTransportControls()?;
            player.CommandManager()?.SetIsEnabled(false)?;
            controls.SetIsPlayEnabled(true)?;
            controls.SetIsPauseEnabled(true)?;
            controls.SetIsEnabled(true)?;
            let frames = Arc::new(AtomicUsize::new(0));
            let counter = Arc::clone(&frames);
            let token = player.VideoFrameAvailable(&TypedEventHandler::new(move |_, _| {
                counter.fetch_add(1, Ordering::Relaxed);
                Ok(())
            }))?;
            player.SetIsVideoFrameServerEnabled(true)?;
            Ok(Self {
                player,
                controls,
                frames,
                token,
            })
        }

        fn play(&self, episode: u32) -> Check {
            let bytes = clip()?;
            let stream = InMemoryRandomAccessStream::new()?;
            let writer = DataWriter::CreateDataWriter(&stream)?;
            writer.WriteBytes(&bytes)?;
            let written = writer.StoreAsync()?.join()?;
            assert_eq!(written as usize, bytes.len());
            writer.DetachStream()?;
            stream.Seek(0)?;
            self.controls.SetPlaybackStatus(Status::Changing)?;
            let source = MediaSource::CreateFromStream(&stream, &HSTRING::from("video/mp4"))?;
            self.frames.store(0, Ordering::Relaxed);
            self.player.SetSource(&source)?;
            self.player.Play()?;
            let session = self.player.PlaybackSession()?;
            let start = Instant::now();
            while session.PlaybackState()? != State::Playing
                || session.Position()?.duration <= 0
                || self.frames.load(Ordering::Relaxed) < 3
            {
                if start.elapsed() > Duration::from_secs(10) {
                    return Err(
                        "WinRT MediaPlayer did not produce moving H.264 video frames".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            assert_eq!(
                (session.NaturalVideoWidth()?, session.NaturalVideoHeight()?),
                (128, 96)
            );
            let display = self.controls.DisplayUpdater()?;
            display.ClearAll()?;
            display.SetType(MediaPlaybackType::Video)?;
            let video = display.VideoProperties()?;
            video.SetTitle(&HSTRING::from(SERIES))?;
            video.SetSubtitle(&HSTRING::from(format!("S01E{episode:02}")))?;
            video.Genres()?.Append(&HSTRING::from("Anime"))?;
            display.Update()?;
            self.publish_position()?;
            self.controls.SetPlaybackRate(session.PlaybackRate()?)?;
            self.controls.SetPlaybackStatus(Status::Playing)?;
            eprintln!("GSMTC decoded episode={episode}, waiting for selected-session observations");
            Ok(())
        }

        // All measured positions are from the real MediaPlaybackSession.
        // Wall time bounds the test only; it is never converted to playback.
        fn publish_position(&self) -> Check {
            let session = self.player.PlaybackSession()?;
            let duration = session.NaturalDuration()?;
            assert_eq!(duration.duration / 10_000, DURATION_MS as i64);
            let timeline = Timeline::new()?;
            timeline.SetStartTime(TimeSpan::default())?;
            timeline.SetEndTime(duration)?;
            timeline.SetMinSeekTime(TimeSpan::default())?;
            timeline.SetMaxSeekTime(duration)?;
            timeline.SetPosition(session.Position()?)?;
            self.controls.UpdateTimelineProperties(&timeline)?;
            Ok(())
        }

        fn pause(&self) -> Check {
            self.player.Pause()?;
            let start = Instant::now();
            while self.player.PlaybackSession()?.PlaybackState()? != State::Paused {
                if start.elapsed() > Duration::from_secs(4) {
                    return Err("WinRT player did not pause".into());
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            self.publish_position()?;
            self.controls.SetPlaybackStatus(Status::Paused)?;
            Ok(())
        }
    }

    struct Evidence {
        db: Library,
        rx: mpsc::Receiver<Result<Observation, miru_detection::Error>>,
        observations: Vec<Observation>,
    }

    impl Evidence {
        fn drain(&mut self) -> Check {
            for event in self.rx.try_iter() {
                let event = event?;
                // Never print an unexpected title, source ID or session key.
                if event.title != SERIES
                    || event.season != Some(1)
                    || !matches!(event.episode, Some(1 | 2))
                    || event.kind != MediaKind::Anime
                {
                    return Err("Windows did not preserve the expected test metadata".into());
                }
                let first = !self.observations.iter().any(|o| o.episode == event.episode);
                let entry = self
                    .db
                    .observe(&event)?
                    .ok_or("unexpected ignored observation")?;
                if first {
                    assert_eq!(entry.viewed_ms, 0, "inherited coverage");
                }
                self.observations.push(event);
            }
            Ok(())
        }

        fn until(&mut self, publisher: &Publisher, episode: u32, paused: bool) -> Check<Entry> {
            let deadline = Instant::now() + Duration::from_secs(if paused { 5 } else { 14 });
            loop {
                self.drain()?;
                if let Some(row) = self
                    .db
                    .list()?
                    .into_iter()
                    .find(|r| r.episode == Some(episode))
                {
                    let ready = if paused {
                        !row.playing
                            && self
                                .observations
                                .last()
                                .is_some_and(|o| o.state == Playback::Paused)
                    } else {
                        row.playing && row.viewed_ms >= 1000 && (episode != 1 || row.watched)
                    };
                    if ready {
                        assert_eq!(row.duration_ms, DURATION_MS);
                        return Ok(row);
                    }
                }
                if Instant::now() >= deadline {
                    return Err("selected GSMTC session did not deliver the required playback state/coverage".into());
                }
                std::thread::sleep(Duration::from_millis(if paused { 100 } else { 800 }));
                let state = publisher.player.PlaybackSession()?.PlaybackState()?;
                if state
                    != if paused {
                        State::Paused
                    } else {
                        State::Playing
                    }
                {
                    return Err(
                        "player left the expected state before the observation arrived".into(),
                    );
                }
                publisher.publish_position()?;
            }
        }
    }

    pub(super) fn run() -> Check {
        if std::env::var("MIRU_GSMTC_ISOLATED").as_deref() != Ok("1") {
            return Err("requires MIRU_GSMTC_ISOLATED=1 on a disposable Windows desktop".into());
        }
        let app = format!("MiruSync.PlayerProbe.P{}", std::process::id());
        // SAFETY: this dedicated test process owns the ID and MTA lifetime.
        unsafe {
            SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(&app))?;
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let _apartment = Apartment;
        eprintln!("GSMTC checking isolated Windows session availability");
        if !players()?.is_empty() {
            return Err("use a fresh session with no other media players".into());
        }
        let exe = std::env::current_exe()?;
        let file = exe
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or("test executable missing")?;
        // An unpackaged app can be reported by executable name. Do not
        // widen this to all players or pick the first session in the list.
        let policy = Policy::selected([app, file.to_owned()]);
        let (tx, rx) = mpsc::channel();
        let mut evidence = Evidence {
            db: Library::memory()?,
            rx,
            observations: Vec::new(),
        };
        evidence.db.set_threshold(25)?;
        let publisher = Publisher::new()?;
        let watcher = watch(policy.clone(), move |event| {
            let _ = tx.send(event);
        })?;
        publisher.play(1)?;
        let first = evidence.until(&publisher, 1, false).inspect_err(|_| {
            if evidence.observations.is_empty() {
                // Do not log the host's session identifiers or media titles.
                eprintln!(
                    "GSMTC diagnostic: {}",
                    match players() {
                        Err(_) => "session discovery unavailable",
                        Ok(ids) if ids.is_empty() => "no visible publisher",
                        Ok(ids) if !ids.iter().any(|id| policy.allows(id)) =>
                            "publisher not identified as the test process",
                        Ok(_) => "selected player visible, no accepted observations",
                    }
                );
            }
        })?;
        assert!(first.viewed_ms >= DURATION_MS / 4);
        publisher.pause()?;
        let paused = evidence.until(&publisher, 1, true)?;
        std::thread::sleep(Duration::from_millis(600));
        publisher.publish_position()?;
        evidence.drain()?;
        assert_eq!(evidence.db.list()?[0].viewed_ms, paused.viewed_ms);
        let first_frames = publisher.frames.load(Ordering::Relaxed);
        publisher.play(2)?;
        let second = evidence.until(&publisher, 2, false)?;
        assert_ne!(first.id, second.id);
        let second_frames = publisher.frames.load(Ordering::Relaxed);
        drop(watcher);
        evidence.drain()?;
        let rows = evidence.db.list()?;
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| !r.playing));
        let observations = &evidence.observations;
        let last = observations.last().ok_or("no observations")?;
        assert_eq!((last.episode, last.state), (Some(2), Playback::Stopped));
        assert!(
            observations[0].session != last.session,
            "reused playback session"
        );
        assert!(
            observations[0].source == last.source,
            "unexpected publisher switch"
        );
        assert!(observations.iter().any(|o| o.episode == Some(1)
            && o.session == observations[0].session
            && o.state == Playback::Stopped));
        let journal = evidence.db.events(0)?;
        assert_eq!(
            journal
                .iter()
                .filter(|e| e.action == Action::Watching)
                .count(),
            2
        );
        assert_eq!(
            journal
                .iter()
                .filter(|e| e.action == Action::Watched && e.media_id == first.id)
                .count(),
            1
        );
        drop(publisher);
        println!(
            "MIRUSYNC_GSMTC_PASS episodes=2 frames={first_frames},{second_frames} viewed_ms={},{} pause=observed stop=drained",
            paused.viewed_ms, second.viewed_ms
        );
        Ok(())
    }
}

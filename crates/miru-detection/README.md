# Native playback observation · T019

Use `players()` only when the user requests discovery. It returns the current
Windows media app IDs without media titles. Pass selected IDs, exactly as shown,
to `Policy::selected`; the default policy is off. Ignored IDs always win. The
all-players policy explicitly opts into browser sessions too, which can include
private tabs. Do not enable it silently.

Keep `watch(policy, callback)?` alive for as long as tracking is wanted. Enqueue
the result of each callback for the engine rather than doing UI work there.
Dropping the watcher on the owning thread joins the worker; drain the queue
afterwards for final stop events. An inactive, paused or ignored player is not
evidence that the user watched anything.

## Boundaries

* [Microsoft GSMTC](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager)
  only sees apps that publish sessions. Packaged apps may need
  `globalMediaControl`. The manager requires Windows 10 1809 or later.
* Subscribe to session-list, metadata, state and timeline changes for all
  **selected** sessions, including concurrent sessions from the same app.
  No per-process scans and no player transport commands. While playing, check
  the actual timeline at least every five seconds when the service is responsive.
  If a selected player starts with a blank title, the same five-second check
  retries metadata while it is playing, even without a new notification.
  Pausing, stopping or receiving an excluded title cancels that retry. No
  history or coverage is inferred for time before identification. A frozen
  timeline is not extrapolated. Missing positions, slow metadata and rapid
  coalesced changes can leave coverage incomplete.
* On a selected player, a published [genre](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties.genres)
  of `Anime` or `アニメ` can set the category of a new entry. A Japanese name
  alone does not set that category. A player may display the series in Title
  and an episode marker such as `S01E02` in [Subtitle](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmediaproperties.subtitle).
  Only the local episode numbers are forwarded when unambiguous; the primary
  numbered title wins. No raw subtitle, genre list or provider ID is stored.
  Changed episode numbers start a new session even if the timeline repeats.
* Source IDs with paths or query strings are excluded. No artwork, URL or
  artist collection. Title screening for trailers/ads is heuristic, not a
  cross-site ad detector or provider match. The engine resolves identity and
  enforces unique-coverage thresholds.
* Run `cargo test -p miru-detection` for the local fixtures. Cross-compilation
  is not evidence of Windows playback. On a Windows test machine, use a
  synthetic clip in an opted-in SMTC player, verify pause/seek/episode switch
  and final stop in the local library, then repeat with a second unselected
  player to confirm it does not enter history.

## Windows system-session probe · opt-in

On a **fresh, disposable, interactive Windows runner** with Media Foundation,
H.264 decoding and the Windows media-session service, from the repository root:

```powershell
pwsh -NoProfile -File ./scripts/windows/Test-Gsmtc.ps1 -IsolatedRunner
```

The script verifies the clip hash and requires both a passing Rust test and its
`MIRUSYNC_GSMTC_PASS` evidence line. The default 300-second timeout includes
compilation; use `-TimeoutSeconds 600` for a cold build. A filtered-out test,
unsupported host, timeout or missing evidence is **not a pass**. Ordinary
`cargo test` checks the MP4 container but skips native playback.

The ignored test refuses pre-existing discoverable sessions. A dedicated
[WinRT frame-server player](https://learn.microsoft.com/en-us/windows/apps/develop/media-playback/play-audio-and-video-with-mediaplayer#use-mediaplayer-in-frame-server-mode)
decodes a silent in-memory clip twice. It publishes its own
[manual system controls](https://learn.microsoft.com/en-us/windows/apps/develop/media-playback/system-media-transport-controls)
with the player's actual position, rate and duration, a Unicode title, Anime
genre and two successive episode subtitles. The normal selected-player watcher
observes only the test app ID or its exact executable name. An in-memory SQLite
library checks first-episode completion at 25%, pause without added coverage,
distinct episode sessions with no inherited credit, and final stop on watcher
teardown. No sign-in, real library, third-party player or network video is used.
This does not validate a displayed window, another player's metadata, seeking,
100% EOF, provider sync or any Windows host on which the test has not run.

The checked-in fixture is 4,491 bytes decoded (SHA-256
`1d08b3e034b4a35bc402e754dd2c8f196f6c840888e850717cb49508efd27a45`).
It needs no external codec tools on the runner. To reproduce in an empty scratch
directory with FFmpeg 7.1.6 (Debian libx264; encoder versions may change bytes):

```sh
ffmpeg -hide_banner -loglevel error -n -f lavfi -i "color=0x184960:size=128x96:rate=10:duration=16" \
  -vf "drawbox=x=12:y=12:w=48:h=48:color=0x35ad9f:t=fill:enable='gte(t,4)',drawbox=x=64:y=36:w=48:h=48:color=0xd79750:t=fill:enable='gte(t,8)',drawbox=x=12:y=12:w=48:h=48:color=0xf8db84:t=fill:enable='gte(t,12)'" \
  -an -map_metadata -1 -c:v libx264 -threads 1 -profile:v baseline -level 3.0 \
  -preset veryslow -pix_fmt yuv420p -g 40 -bf 0 -movflags +faststart two-squares.mp4
python3 -c "import pathlib, textwrap; print('\n'.join(textwrap.wrap(pathlib.Path('two-squares.mp4').read_bytes().hex(),96)))" > two-squares.mp4.hex
```

## One selected mpv video · T020

On Unix, `play_mpv(&path, callback)` starts mpv from PATH for exactly one
local file. [mpv JSON IPC](https://mpv.io/manual/stable/#json-ipc) travels
over an unnamed inherited descriptor. There is no listening socket or public
endpoint. The child reads no user mpv configuration and loads no user scripts.
Only that file is opted in. Observation stops if the player changes files.
The source token is `mpv:local`; the library receives the filename, not the
directory. Keep the callback short and run playback off the UI thread.

The player must publish video format, a usable timeline and a matching path.
The adapter consumes every protocol event and coalesces frame bursts into
confirmed positions and state transitions. When both clocks agree, use the
output audio timestamp rather than treating a decoded frame as presented.
A seek or invalid playback rate breaks viewing continuity. EOF alone does not
prove a clip was watched.

The private child keeps its timeline available only through the final
readback. On `eof-reached`, at least three contiguous frame intervals near
the endpoint must precede one read-only snapshot of the same file, its
duration, exact playback position, playback speed, video format and live
state. A seek, pause, buffering, source change or incomplete reply cancels
the terminal observation. The adapter never fills a gap with elapsed time.
mpv's [EOF signal](https://mpv.io/manual/stable/#events) may also mean
incomplete media. Missing position reports, variable frame timing, silent
tracks that stop at the final frame's start and heavy scheduling jitter can
still leave strict 100% coverage short. A manual correction is preferable
to marking unseen material as watched.

To run the three real headless mpv tests separately from the portable fixtures,
install mpv and FFmpeg, then run from the repository root:

```sh
fixture_dir=$(mktemp -d)
export MIRU_MPV_FIXTURE="$fixture_dir/MiruSync.fixture.S01E01.mp4"
bash scripts/make-playback-fixture.sh "$MIRU_MPV_FIXTURE"
cargo test -p miru-detection real_mpv_ -- --ignored --nocapture
```

One case plays the synthetic clip through to EOF and checks the local SQLite
journal. A second sends the same captured mpv observations to six separate
SQLite libraries set to 1%, 25%, 50%, 75%, 90%, and 100% (T083). It checks
immediate Watching, completion at the first qualifying credited interval,
no duplicate journal entry after replay, and cleared playback at stop.
The default matrix permits conservative 100% undercount but never a
premature completion. To require complete endpoint evidence for a trial:

```sh
MIRU_MPV_REQUIRE_100=1 cargo test -p miru-detection real_mpv_threshold_matrix -- --ignored --nocapture
```

The third case pauses and seeks from one second to fourteen seconds in its
own isolated test process; it must not produce a Watched event. These
checks do not validate Windows, an interactive mpv window, or account sync.

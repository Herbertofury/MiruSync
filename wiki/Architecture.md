# Follow an observation

A media session reports playback. The local library turns credible intervals into viewing progress. A remote account change needs its own evidence.

## A local recording

1. **Select a source.** The Windows adapter in `miru-detection` uses system media sessions. The `miru-tool watch` command listens to the exact player you chose, not every video on the machine.
2. **Receive an observation.** The data includes a source, session, title, playback state, time of observation and position. Duration, media type, speed and episode information help interpret the sample.
3. **Resolve identity.** `miru-core` interprets the title. A local record is not a provider identity. Don't collapse a remake, an absolute anime episode or a special into another item because the titles look alike.
4. **Update local state.** [MiruCore](../crates/miru-core/README.md) keeps library data in SQLite across processes. An observed position and distinct played intervals answer different questions. [Read the worked example](Coverage.md).
5. **Inspect the result.** The GPUI desktop and `miru-tool list` can point at the same library. Agreement after reopening is stronger evidence than a changed screen alone.

## Selected-file playback

On Unix the [mpv adapter](../crates/miru-detection/README.md) observes a single child process through a private inherited connection. It uses the file's name for local identification. Dropping a second file into the player is not consent to track that second file. This path is separate from Windows system media sessions.

## The provider boundary

`miru-bridge` is the local-to-provider boundary. In a correct delivery path, an explicitly chosen account and media mapping precede a network request. A saved event must not become a successful delivery merely because it was queued. [SIMKL evidence](SIMKL.md) explains how to distinguish the two.

## Independent lifetimes

The terminal listener runs until you stop it. Closing a graphical window isn't proof of a resident tray service, automatic startup or background recovery. Those require separate Windows verification. The desktop must not need an always-open website to track playback.

| Component | Role | Scope |
| --- | --- | --- |
| MiruCore | Local domain and database | Native Rust |
| MiruSync desktop | Library and local edits | Native Rust + GPUI |
| MiruBridge | Provider operations | Live verification pending |
| [MiruSync Connect](Connect.md) | One selected HTML video and local export | Chromium preview, manual replay |
| MiruBrowse | [Public SIMKL pages](SIMKL.md#open-a-public-page) on demand | Windows WebView2 runtime unverified |
| MiruCalendar | Deduplicated, time-zone-aware releases | Planned |

## Verify the workspace

Run from a complete checkout with the locked dependencies and required platform libraries:

```sh
cargo fmt --all -- --check
cargo test --locked --workspace
```

A passing unit suite does not verify Windows playback, credentials or browser sessions. [Release checks](Readiness.md) and [benchmark protocol](Benchmarks.md) cover those separately.

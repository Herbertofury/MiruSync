# MiruCore

MiruSync's local library. One Rust handle owns a SQLite connection and a sampling boundary. A second process can read the same library without inheriting the first process's playback continuity. No GUI, player, provider login or network connection is required.

## Track a title

```rust
use miru_core::{Action, Library, Observation, Playback};

let library = Library::memory()?;
let mut capture = Observation {
    source: "example-player".into(),
    session: "one".into(),
    title: "Evening Light S02E07.mkv".into(),
    duration_ms: 20_000,
    at_ms: 1_000,
    state: Playback::Playing,
    ..Observation::default()
};
let first = library.observe(&capture)?.unwrap();
assert!(first.playing && first.watching && !first.watched);

capture.at_ms += 10_000;
capture.position_ms = 10_000;
let halfway = library.observe(&capture)?.unwrap();
assert!(halfway.playing && halfway.watched);
assert_eq!(halfway.viewed_ms, 10_000);
assert_eq!(library.events(0)?[1].action, Action::Watched);
# Ok::<(), miru_core::Error>(())
```

- Supply an opaque source and session, a display title or local media filename, and increasing capture times in Unix milliseconds. Filter non-content playback in the adapter. Send `excluded: true` to interrupt evidence for a private or excluded segment.
- Use a real playback timeline. Do not extrapolate from a clock. Send state, rate and seek boundaries promptly and resample active playback within 15 seconds. Longer gaps, jumps beyond a plausible speed, invalid captures and restarts do not earn credit. An unreported small seek indistinguishable from ordinary playback cannot reliably be classified from two samples.
- A bookmark is not viewed time. Coverage is the union of actual played ranges. Unknown duration does not earn coverage. The threshold defaults to 50%, uses exact integer comparisons and accepts 1–100%. An individual source overrides the category, which overrides the global setting. New evidence triggers evaluation, not editing a setting.
- `watching` records that playback began in this pass. `playing` is a short live lease; use `next_playback_expiry_ms()` for one-shot UI refresh. `watched` is independent. Explicit unwatch preserves evidence and prevents immediate auto-completion. `start_rewatch` begins a new pass while retaining history.
- Matching is local, not a remote identity guarantee. Aliases are user-confirmed. A range spanning episodes remains one local entry. A local journal row is not proof of provider acknowledgment.

## Protect the library

`Library::open(path)` opens or creates the library. `default_db_path()` honors `MIRUSYNC_DB` or chooses the user's data location. Avoid shared directories: the SQLite database and snapshots hold private viewing history in plaintext.

Use `library.backup_to(new_path)` instead of copying an active SQLite file. `Library::restore_to(snapshot, new_path)` requires a new filename in an existing directory. Open the recovered copy explicitly. Both operations reject existing destination files or associated journals, and validate the schema, SQLite integrity and playback evidence before publishing the file. A backup is not an authenticity signature; only restore files you trust.

Snapshots retain the local library ID, aliases, preferences, coverage and event journal. They exclude live sessions and do not back up provider credentials or separate queues. Do not run provider delivery from both a restored library and its original.

## Reproduce the local checks

From the workspace, run `cargo test -p miru-core` and `cargo run --release -p miru-core --example core_baseline -- 10000`. The benchmark uses a temporary synthetic library, checks 288 captures and loads every inserted item. It measures local storage work, not player detection, UI latency or provider delivery.


### Explicit fixture replay

`miru-tool replay <database> <observations.jsonl>` is for a disposable
library. It parses the complete JSONL file before opening the library, then
checks and applies the observations in one transaction. If a row is rejected
or a storage error interrupts replay, no entries, credits or watch events from
that batch are committed. For row errors, the command points to the source
line. A newer replay row that would take over an already active player
session rejects the whole file instead. A successful replay clears only its
own playback leases, even when the fixture ends while playing, without
adding a stop or watch event. Duplicate, stale, excluded and otherwise ignored observations retain
their existing behavior. Live tracking still checks and commits samples
individually so invalid samples can break the previous playback interval.

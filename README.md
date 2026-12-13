# MiruSync

**Watch anywhere. Sync everywhere.** A native Rust + GPUI project for managing anime, shows, and films across local players and tracker accounts.

MiruSync is under development. The [acceptance ledger](project/STATUS.md) distinguishes tested code from work that still needs platform, provider, and release evidence. The [original brief](project/BRIEF.md) defines the full product; the [comparison baseline](project/COMPETITORS.md) does not claim a performance win.

## Start from source

Use the repository's pinned Rust toolchain. Windows is the primary target; Linux also has a development lane for the native interface.

```sh
cargo build --locked --workspace
cargo run --locked -p miru-desktop
```

For a disposable local library, point the desktop at an explicit path:

```sh
cargo run --locked -p miru-desktop -- --db mirusync-preview.sqlite
```

Run the offline diagnostic tool without any provider account:

```sh
cargo run --locked -p miru-tool -- --help
cargo test --locked --workspace --all-targets
cargo build --locked -p miru-tool
bash scripts/smoke-offline.sh
```

On Windows, live local tracking is explicit and player-scoped. Start playback in
a compatible player, list the IDs exposed by Windows, then copy exactly one ID
from that list. Use the same database path for the desktop preview.

```powershell
cargo run --locked -p miru-tool -- players
cargo run --locked -p miru-tool -- watch mirusync-preview.sqlite '<exact-player-id>'
```

Press Ctrl+C in the tracker console to stop. A player missing from the list is not
verified; the tracker does not scan all processes or media files as a fallback.
Desktop Windows playback and provider delivery still need live test evidence.

Do not point development builds at an existing personal library before testing a separate copy. The program does not require personal tokens for local work.

## Project surfaces

- [Hub source](site/) and [Wiki source](wiki/)
- [Acceptance ledger](project/STATUS.md) and [full brief](project/BRIEF.md)
- [Contributor contract](AGENTS.md)

The tracking preview's Windows workflow adds disposable regression checks for
all-or-nothing replay and offline SIMKL watchlist review. The candidate ZIP
includes the synthetic `watchlist-review.json` sample. After extracting the
ZIP, try it in PowerShell without signing in:

```powershell
.\miru-bridge.exe snapshot-preview .\watchlist-review.json
```

This prints a review, never applies a watchlist or connects to SIMKL.

A GitHub Actions portable candidate is not a signed installer, and neither a compile nor a web preview establishes native playback or real account support. Require the precise source SHA, platform test receipt, and checksum before distributing a release.

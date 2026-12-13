# Find the failing step

Keep your original database intact. Start with one invented title in a disposable copy, and stop at the first step that fails.

## Portable ZIP

- **No desktop app:** If you see another ZIP, use **Extract All** on it. If you see `Cargo.toml`, you have the source archive. Look for `mirusync.exe` rather than opening a command-line helper.
- **A file is missing, unfamiliar or changed:** Don’t mix previews, run a partial copy or disable security tools. Check the source revision in `BUILD.md` against the original download details. Extract a trusted copy to a new folder and [check the files again](Windows-Preview.md#check-package).
- **No Watch history or sample file:** An older preview can have the same ZIP name. Check the source revision before assuming a player broke.
- **An empty library after restarting:** Double-clicking uses the environment or default path. If you started with `--db .\preview.sqlite`, reopen from the same folder with [the same command](Windows-Preview.md#first-run).

## Cannot start

- **Cargo cannot find a manifest:** use the workspace folder containing `Cargo.toml`, not the `site` or `wiki` directory. The static hub isn't the application.
- **Missing compiler, SDK or native libraries:** compare your target with [the build prerequisites](Getting-Started.md#before-you-start). Keep the lockfile; don't remove it to suppress a version error.
- **The window fails but the tool runs:** check whether a real desktop session and compatible graphics stack are available. Use `miru-tool list` on the same database before assuming data was lost.

## Empty library

Check `--db`, `MIRUSYNC_DB` and [the default path](Privacy.md#find-the-database). A new path can lead to a different, empty library. If the database is busy, stop the listener and close other instances before retrying. If it is unsupported, preserve the file and check which build created it. Don't force a migration.

## Missing or wrong episode

1. Confirm the clip is playing, not paused on a preview. Use [Media players](Windows-Preview.md#try-a-player) or [command-line discovery](Getting-Started.md#check-playback-on-windows).
2. If no player is listed, don't guess a process name. A player may not publish a usable system session. Check [the player matrix](Support-Matrix.md#players).
3. If the player is listed but the title is wrong, test a uniquely named file. Record the expected year, season and episode using a synthetic example. Do not merge look-alike titles.
4. If the episode changes without the window changing, check a second episode separately. Keep ambiguous matches local.

## Position changed but watched did not

A jump to the end doesn't count the skipped interval. Replay a continuous stretch without seeking. Check the configured percentage, whether timing is available, and whether the current section was already counted. [See the 24-minute example](Coverage.md#a-24-minute-episode).

## My browser export is missing

The extension keeps the recording in the selected tab until you save it. A file download request is not proof of a completed download. [Check the recording and export](Connect.md#if-something-looks-wrong) before navigating away.

## Local only

The local walkthrough doesn't transmit anything. Check [the SIMKL boundary](SIMKL.md) before expecting an account change. For an ambiguous remote result, verify the account and episode on the provider before retrying. Do not reconnect a different account or delete history to clear a queue.

## Report a problem

Copy the outline below and replace private names with synthetic ones. Include the first failing step, not your whole log.

```text
Build / OS / player version:
Test input (invented title + duration):
Actions (including pause, seek, episode switch):
Expected vs actual state after reopening:
Where it failed: detection / identity / local save / account
```

[What to redact](Privacy.md#what-never-goes-in-a-report) · [Start a clean test](Getting-Started.md)

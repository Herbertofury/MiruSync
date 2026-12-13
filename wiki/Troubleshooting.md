# Find the failing step

Keep your original database intact. Start with one invented title in a disposable copy, and stop at the first step that fails.

## Setup

- **Windows blocks the file or asks for administrator access:** Stop. Check the [exact package and hash](Windows-Preview.md#choose-a-download). Don’t bypass a warning. MiruSync Setup is intended for your own Windows account.
- **No desktop shortcut:** Search for **MiruSync** in Start. For a portable ZIP, open the extracted `mirusync.exe` instead.
- **After an update:** Don’t uninstall or delete the data folder to fix a missing library. [Check the database path](Privacy.md#find-the-database) before [going back](Windows-Preview.md#uninstall-or-go-back).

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

## Wrong anime episode

- **Season 2 became episode 1 or 13:** stop tracking and compare the release year and episode title on the [exact SIMKL entry](SIMKL.md#review-an-anime-episode). Don't relabel TV numbering as anime to force a match.
- **A range or special won't link:** keep it local. One observation doesn’t prove two watches. An OVA may have its own entry or be listed as a special.
- **Right number, wrong show:** use **Forget link** in MiruBrowse. This clears a website shortcut only. Check any separate [queued event](SIMKL.md#what-counts-as-success) before attempting a correction.

## Position changed but watched did not

A jump to the end doesn't count the skipped interval. Replay a continuous stretch without seeking. Check the configured percentage, whether timing is available, and whether the current section was already counted. [See the 24-minute example](Coverage.md#a-24-minute-episode).

## WebView2

**No MiruBrowse button?** Check the build first. The earlier `d1c45fa` ZIP doesn’t include this feature. Installing the runtime won’t add it to that build.

**“WebView2 could not start”** affects the embedded site. Try **Open in system browser** for the selected link or **Visit in system browser** for SIMKL home. To use the embedded view, check the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) and restart MiruSync. On a managed PC, ask your administrator about a missing runtime.

**Page blocked or wrong episode?** Use a [public media link](SIMKL.md#open-a-public-page), not a sign-in page or redirect. Confirm the show and episode. Sign-in, downloads and other sites don’t belong in this panel. A failed page load doesn’t mean your local history was lost.

## My browser export is missing

The extension keeps the recording in the selected tab until you save it. A file download request is not proof of a completed download. [Check the recording and export](Connect.md#if-something-looks-wrong) before navigating away.

## Local only

- **No anime commands:** check `miru-bridge --help`. The v0.1.0 manual bridge doesn't include the [v0.1.1 supervised watch](SIMKL.md#opt-in-to-an-anime-queue). Signing into the site won't add commands.
- **Watched but not sent:** check the library path and the API account. A local watch, a pending delivery and a provider acknowledgement are different states.
- **Timeout or unknown result:** [look up the exact episode](SIMKL.md#check-the-exact-episode). Don’t switch accounts, delete the queue or retry to see whether the first attempt worked.

## Report a problem

Copy the outline below and replace private names with synthetic ones. Include the first failing step, not your whole log.

```text
Version or build / Setup or Portable / Windows version:
First failing step and exact error (remove private details):
Expected result vs what happened after reopening:
If relevant: player or WebView2 version, invented title and duration:
```

[What to redact](Privacy.md#what-never-goes-in-a-report) · [Start a clean test](Getting-Started.md)

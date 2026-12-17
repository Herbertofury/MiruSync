# What is ready?

**The Windows v0.1.1 prerelease is available.** [Choose Setup or Portable](Windows-Preview.md#choose-a-download), then [check your player locally](Readiness.md#capture-a-windows-trial). Live SIMKL delivery is a separate test.

## Package evidence

The [installer receipt](https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/windows-install-evidence.json) for `0b4dfdb8f2c0670fff0daf42d99c6bc8d8a5a692` records a [Windows x64 CI run](https://github.com/Herbertofury/MiruSync/actions/runs/49142125882) on OS build 26100. It checked installed files, the Start shortcut and uninstall entry, two native window launches and removal with a separate synthetic library preserved.

That run did **not** test real player timing, interactive library edits, WebView2 navigation, a live account or performance against another tracker. The receipt covers Setup, not a Portable desktop session.

## v0.1.2 candidate

The [exact Windows CI run](https://github.com/Herbertofury/MiruSync/actions/runs/49150587270) built source `1fdb0000b97a87b8b14f302806f6ae55032ea854`. The [candidate artifact](https://github.com/Herbertofury/MiruSync/actions/runs/49150587270/artifacts/16691733157) requires GitHub sign-in and may expire. It is not a public stable release. Use the [v0.1.1 prerelease guide](Windows-Preview.md#choose-a-download) for the current public downloads.

Setup upgraded the v0.1.1 preview in place on the Windows x64 runner, reopened the window, and preserved the synthetic library through uninstall. Separate same-source tests exercised two test clips and the native embedded browser with an offline page. They do not verify a Portable desktop session, a user-selected player with a full episode, or live SIMKL sign-in or sync.

## Evidence

The [acceptance ledger](../project/STATUS.md) includes earlier builds. Match each result to its own revision. This index groups the [original requirements](../project/BRIEF.md) by question, not by completion percentage.

| Question | Scope |
| --- | --- |
| What has been compared, and on what hardware? | T001–T008, T074–T082, T118–T119 |
| What runs in the background, and how much does it cost? | T009–T018 |
| Which players and filenames are understood? | T019–T024, T121 |
| Can I connect SIMKL or use an actual provider website? | T025–T036, T124 |
| Which desktop controls and playback indicators work? | T037–T042, T073 |
| Which other accounts can I use independently? | T043–T047, T086–T091, T122 |
| How are privacy, recovery and updates handled? | T048–T053, T116–T117 |
| What was built, tested and packaged? | T054–T062 |
| Is a watch counted at the right time and only once? | T063–T072, T083–T085 |
| Which browsers and streaming sites work end to end? | T092–T102, T120, T123 |
| Can I discover releases or manage a large library? | T103–T115, T125 |

## Capture a Windows trial

**Local only.** Use a private Windows test session, a non-private clip with a known episode and one standalone player. Stop other trackers and leave the clip paused at the start. In PowerShell beside the [checked programs](Windows-Preview.md#choose-a-download), run:

```powershell
$trial = New-Item -ItemType Directory -Path (Join-Path $env:LOCALAPPDATA ("MiruTrial-" + [guid]::NewGuid()))
$db = Join-Path $trial.FullName 'trial.sqlite3'
Get-FileHash -Algorithm SHA256 -LiteralPath .\mirusync.exe, .\miru-tool.exe, .\miru-bridge.exe |
    Select-Object @{Name='File';Expression={Split-Path -Leaf $_.Path}}, Hash |
    Export-Csv -NoTypeInformation -NoClobber -LiteralPath (Join-Path $trial.FullName 'build.csv')
Get-Content .\BUILD.md
.\miru-tool.exe players
```

Keep this terminal open. If the player is missing or ambiguous, record **blocked** and [stop here](Troubleshooting.md#missing-or-wrong-episode). Otherwise, choose its exact ID. This uses a new database with the default 50% threshold.

```powershell
$player = Read-Host 'Exact player ID'
if (@(.\miru-tool.exe players) -ccontains $player) {
    .\miru-tool.exe watch "$db" "$player"
} else { throw 'Player not found' }
```

Wait for **Tracking only** before pressing Play.

1. Play a short stretch at normal speed, pause, jump past halfway and resume briefly. Pause again. Press **Ctrl+C** in PowerShell and run `.\miru-tool.exe list "$db"`. The jump must not count as viewed time or complete the episode.
2. Return to the start. Repeat **only the player block** with the same database. Play continuously past halfway. Stop the player, press **Ctrl+C**, then inspect the result:

```powershell
.\miru-tool.exe list "$db"
.\miru-bridge.exe events "$db"
.\mirusync.exe --db "$db"
```

Compare viewed percentage with time actually played, not the last position. Expect one **Watched** event for the correct episode. Check **Watch history** (Ctrl+H), quit, and repeat the last line to check persistence. A missing event, early completion or wrong episode is a failed trial. Repeat with a fresh directory for each player and package.

**Keep privately:** `build.csv` contains only binary names and hashes. Note the package hash, OS and player versions, expected versus observed timing, event count and whether the same result reopened. Don’t post the directory, command output or library. [Prepare a redacted report](Troubleshooting.md#report-a-problem).

## Windows checks

These are **tests to run**, not passing results. Test [Setup and Portable](Windows-Preview.md#choose-a-download) separately, with an isolated library and a non-private clip. Record the source commit, exact filename, SHA-256, OS build and app versions with each result. A CI build or file hash does not demonstrate interactive playback.

| Path | What would count as a pass |
| --- | --- |
| **Setup and removal** | With a standard Windows user, install without elevation, launch from Start, upgrade and uninstall. Check program files and shortcuts separately from the user library, queue and custom data. Verify that data survives. Test [rollback](Windows-Preview.md#uninstall-or-go-back) with a separate copy. |
| **Portable** | Extract into a fresh writable folder. Run without Setup. Check the normal and custom database paths, restart from a different folder and confirm which library reopens. |
| **Launch and save** | On a clean Windows desktop, check the package, launch the app, add an invented episode and bookmark it. Reopen the same library. Confirm the bookmark, zero viewing credit and retained local edits. Verify backup and restore into a separate file. |
| **Player and history** | Identify the exact player and episode. Compare play, pause, seek and rewind to actual time viewed. Check one completion per pass, switch episodes, stop, restart and confirm no further capture without opt-in. Repeat with two active players, only one selected. |
| **Browser playback** | Install Connect in a test profile, select one eligible video, save observations and replay into a fresh library. Verify only the chosen title gained valid credit. Test every browser and site separately. |
| **SIMKL API** | On an explicitly approved test account, confirm identity in the system browser. Only with separate write approval, send one reviewed event and verify the exact movie or episode remotely. Test cancellation, expiration, offline retry and uncertain delivery without duplicates. |
| **Anime opt-in** | For [v0.1.1 supervised playback](SIMKL.md#opt-in-to-an-anime-queue), use a fresh episode with a confirmed parent ID, not the local trial database. Verify no write by default, no guessed season, range, special or remake, and no transfer from a replay. Test queue persistence, cancellation, account changes and ambiguous replies. [Check before and after](SIMKL.md#check-the-exact-episode). A receipt alone does not establish remote history. |
| **SIMKL website** | In a build that includes MiruBrowse, open a public episode in WebView2. Verify its identity, back/forward/reload, resize, library return and browser teardown without changing watch history. Check the explicit system-browser option with WebView2 missing. Embedded sign-in and session restoration are not certified. |
| **Account separation** | With the website signed out or using a different authorized test account, API identity, queue ownership and pending operations must not change. Website login is not API authorization. |

Keep each result separate: **not run**, **blocked**, **failed** or **passed for this build**. Record the first mismatch and [redact the report](Privacy.md#what-never-goes-in-a-report). Only an explicit [evidence entry](Compatibility.md) qualifies a particular combination.

## Release gates

**G001 is open.** A development checkout, a binary that compiles, a screenshot and a successful fixture are all different from a tested release.

- **Local playback:** verify the actual player and UI across pause, seek, restart, two simultaneous players, episode changes and rewatches. Test thresholds at 1%, 25%, 50%, 75%, 90% and 100%.
- **Account delivery:** use an authorized account, confirm the exact media identity and remote change, and exercise offline recovery, expiration, conflicts and account isolation.
- **Browser and desktop:** verify approved sites, accessibility, session persistence, resource release, tray behavior and uncapped library workflows on the intended operating system.
- **Performance:** attach [matched workload evidence](Benchmarks.md) with misses and regressions, not just successful timings.
- **Distribution:** verify the actual Windows package, provenance, checksum, install, restart, rollback and recovery. Check source, published documentation and complete private checkpoint readback separately.

[Try the independent local check](Getting-Started.md) · [Inspect support by source](Support-Matrix.md)

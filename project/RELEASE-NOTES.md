# MiruSync v0.1.0 · Windows x64 preview

Start with a local library. Add a title, bookmark an episode, review filenames before importing, and revisit your watch history. No SIMKL account is required.

Already have a library? Stop tracking and back it up **before** changing builds. Setup and Portable share the default library. Use the separate test command below to try this version without opening your existing data.

## Choose one Windows download

- **Setup:** `MiruSync-0.1.0-Windows-x64-Setup.exe` is the per-user installer. Run it under your normal Windows account, then open **Start → MiruSync**. The intended program folder is `%LOCALAPPDATA%\Programs\MiruSync`.
- **Portable:** `MiruSync-0.1.0-Windows-x64-Portable.zip` needs no installation. Choose **Extract All**, keep the files together and open **mirusync.exe**. The other executables are command-line tools.

Use the matching release asset, not a source-code archive or an earlier Actions preview. Compare its SHA-256 with the trusted checksum for that exact filename. If the checksum differs, Windows blocks it or Setup asks for elevation, stop and check the package. Don’t disable security protections.

## Try one episode

1. Select **Add media** and enter `Aerial River S01E03`. Check the episode, then select **Add to library**.
2. Edit **Playback position**, enter `7:05` and save. A bookmark does not earn viewing credit.
3. Select **Mark watched**, then open **Watch history** with Ctrl+H. Quit and reopen the same library to check the result.

For a separate test, open PowerShell in the program folder and run the following. Keep the terminal open and repeat only the last line to reopen the same test.

```powershell
$db = Join-Path $env:LOCALAPPDATA ("MiruSync-test-" + [guid]::NewGuid() + ".sqlite3")
$db
.\mirusync.exe --db "$db"
```

## What to expect

- **Windows 11 x64** is the primary target. Treat this as a preview, not a stability or performance guarantee. Building on Windows and running offline tests do not certify every desktop, player or provider.
- **Player detection is experimental.** Start a non-private clip, press Ctrl+P, choose **Find players**, select only your player and choose **Track selected apps**. Select **Stop tracking** when finished. A listed player may not report usable timing.
- **MiruBrowse** is for public SIMKL media pages. In builds that include it, press Ctrl+B and check the exact show and episode before opening. The in-app view needs the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). A system-browser option is available. Embedded account login and persistent signed-in sessions are not part of this walkthrough.
- **Local history is not SIMKL sync.** Opening a web page does not authorize the API. The offline watchlist sample uses synthetic data. Live account reads and delivery are not verified here. Don’t send sample events to a real account.

## Upgrading or going back

Both versions normally use `%LOCALAPPDATA%\MiruSync\library.sqlite3`. A `--db` argument or `MIRUSYNC_DB` can change that. Before changing versions, stop all listeners, close MiruSync and keep a private copy of the database, its adjacent provider queue and any matching SQLite journal, WAL and SHM files.

**Setup:** Use **Settings → Apps → Installed apps → MiruSync → Uninstall**. Removal is designed to leave user data alone. Check your backup and never delete the library folder as part of uninstalling. **Portable:** Set the extracted folder aside. It may contain a custom database. For rollback, use a trusted previous build with a separate copy of its pre-upgrade library, not the only copy of your current data.

**Reporting a problem:** Include Setup or Portable, Windows version, build, first failing step and expected versus actual result. Use an invented title. Omit personal history, full paths, account details, authorization links, tokens, cookies and database files.

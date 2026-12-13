# Open MiruSync on Windows

Choose **Setup** for a Start menu shortcut or **Portable** to run from a folder. Your first episode needs no account, media player or Rust installation.

> **Windows 11 x64 is the target.** These are preview instructions, not a claim of stable support. Use only files supplied with the build you chose. If Windows blocks one, stop and check its origin. Don’t disable protection.

## Choose a download

Choose **one** unsigned Windows x64 package from the [v0.1.1 prerelease](https://github.com/Herbertofury/MiruSync/releases/tag/v0.1.1):

- [MiruSync-0.1.1-Windows-x64-Setup.exe](https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/MiruSync-0.1.1-Windows-x64-Setup.exe) · [Install for this user](Windows-Preview.md#install-mirusync)
- [MiruSync-0.1.1-Windows-x64-Portable.zip](https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/MiruSync-0.1.1-Windows-x64-Portable.zip) · [Run from a folder](Windows-Preview.md#unzip-the-preview)

Already use MiruSync? Stop tracking, quit the app and [back up the library](Privacy.md#keep-a-separate-archive) before changing versions. Setup and Portable normally use the **same library** for your Windows account.

To check a download, open the folder in File Explorer, type `powershell` in the address bar and press Enter. Run this command, then enter the exact filename, including the extension, without quotes:

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Downloaded filename") | Select-Object -ExpandProperty Hash
```

Compare all 64 characters with the line for **that file** in [v0.1.1 SHA256SUMS](https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/SHA256SUMS). This is the download list, not the manifest inside the ZIP. Stop on any difference. [See what the Windows run checked](Readiness.md#package-evidence).

## Install MiruSync

1. Open the **Setup.exe** file for your version. Setup is designed for the current user, without administrator rights. If asked to elevate, stop and verify the package.
2. Keep the default program location, `%LOCALAPPDATA%\Programs\MiruSync`. Don’t choose your library folder.
3. Finish setup. For a new library, open **Start → MiruSync**. To protect an existing library, skip automatic launch if offered and use the [separate test path](Windows-Preview.md#first-run) below.

## Unzip the preview

1. Right-click the portable ZIP and choose **Extract All**. Use a new, private folder you can write to. For older GitHub Actions downloads, extract the outer archive first if it contains another ZIP.
2. Open the extracted folder. Keep **mirusync.exe**, `miru-tool.exe`, `miru-bridge.exe` and the supporting files together. Only **mirusync.exe** opens the desktop. If you see `Cargo.toml` instead, you have [source code](Getting-Started.md).
3. If supplied, open `BUILD.md` as text and compare **Source commit** with your download details. The earlier unsigned `MiruSync-Windows-x64-preview.zip` can have different contents under the same name. Don’t mix files from different builds.

## Check package

**For the nine original files in the v0.1.1 Portable ZIP or the earlier `d1c45fa` preview.** The three programs above come with `BUILD.md`, `README.md`, `STATUS.md`, `LICENSE-GPUI`, `watchlist-review.json` and `SHA256SUMS`. The last file lists the hashes of the other eight. This check does not apply to an installer or a different file layout.

A match checks internal consistency, not the publisher. A modified package could include a modified manifest. [Check the original download](Windows-Preview.md#choose-a-download) separately. For missing or changed files, [stop before opening](Troubleshooting.md#portable-zip).

## First run

**New to MiruSync?** Launch from Start after Setup, or double-click **mirusync.exe** in the extracted portable folder. By default, your [library](Privacy.md#find-the-database) lives in `%LOCALAPPDATA%\MiruSync`, not beside the program.

**Already have a library, or just testing?** Instead, open PowerShell in the folder containing `mirusync.exe`. This example makes a fresh database outside the program folder. Keep the terminal open. To reopen that same test, repeat only the last line.

```powershell
$db = Join-Path $env:LOCALAPPDATA ("MiruSync-test-" + [guid]::NewGuid() + ".sqlite3")
$db
.\mirusync.exe --db "$db"
```

If you started an older preview with `.\mirusync.exe --db .\preview.sqlite`, run that exact command from the **original folder** to reopen it. Don’t create a new database to recover a missing title.

1. Choose **Add media** (Ctrl+N). Type `Aerial River S01E03`. Check the suggested episode, then select **Add to library**. Expect **Not watched**.
2. Select the pencil by **Playback position**, enter `7:05` and select **Save**. **Actually viewed** should stay at zero. A bookmark isn’t viewing credit.
3. Choose **Mark watched**. Open **Watch history** (Ctrl+H) and find **Marked watched** for that episode. Open its row to return to the title.
4. Quit with Ctrl+Q. Reopen using the same method. Search for `Aerial River` with Ctrl+F. Look for episode 3, the bookmark and the watched flag. Choose **Mark unwatched** to reverse the flag without erasing the history.

To try filenames instead, choose **Files** (Ctrl+O), select one or more test videos and review the matches. Uncheck incorrect ones before **Add selected to library**, or choose **Cancel**. Importing a filename doesn’t play it.

## Try a player

**Experimental on Windows.** Use a non-private test clip in a standalone player, not your browser. App-level tracking can include private tabs. Don’t run a second tracker during this test.

1. Start playback. Open **Media players** (Ctrl+P) and choose **Find players**. This lists app IDs, not titles. If nothing appears, try **Find again**. [Not every player supplies timing](Support-Matrix.md#players).
2. Select only the intended app. Choose **Track selected apps**, then **Back to library**. If paused, first choose **Resume tracking**. Returning to the library does not stop tracking.
3. Check **Playing now**, the episode and the viewed time. Pause, then skip forward. The skipped interval should not count. If the wrong title appears, stop rather than correcting a different episode.
4. Press Ctrl+P, choose **Stop tracking** and wait for **Desktop tracking off**. Check the local record in **Watch history**. An independent command-line listener needs its own Ctrl+C.

[Capture a Windows trial](Readiness.md#capture-a-windows-trial) to check the exact build, player, viewing credit and saved event without signing in.

## Browse SIMKL

In builds with **MiruBrowse**, select a title and press Ctrl+B. [Open a public page](SIMKL.md#open-a-public-page) or use your system browser. For anime, [check the title ID and episode](SIMKL.md#review-an-anime-episode) before trusting the destination. Neither opening nor saving a link authorizes account sync. The earlier `d1c45fa` ZIP has no MiruBrowse panel.

## Preview a watchlist

In a portable build with `watchlist-review.json`, run this optional example in PowerShell from the extracted folder. It reads the included **synthetic** file, not your library.

```powershell
.\miru-bridge.exe snapshot-preview .\watchlist-review.json
```

Look for `offline_review`, **Synthetic Series** and **Synthetic Film**. A possible removal is a review item, not a deletion. This does not sign in, contact SIMKL or change your list. [Local tracking, API access and the website](SIMKL.md#three-separate-states) are separate.

## Uninstall or go back

1. Stop tracking, quit MiruSync and close any separate listeners. [Save a private backup](Privacy.md#keep-a-separate-archive), including any custom database and adjacent queue. Keep the pre-upgrade backup separate.
2. **Installed:** In [Windows Settings](https://support.microsoft.com/en-us/windows/apps/uninstall-or-remove-apps-and-programs-in-windows), open **Apps → Installed apps → MiruSync → … → Uninstall**. Setup is intended to remove program files and shortcuts, **not your library**. Verify your data remains. Never delete `%LOCALAPPDATA%\MiruSync` to uninstall.
3. **Portable:** No uninstaller is needed. Set the extracted folder aside. It may contain `preview.sqlite` or another custom database. Don’t discard it until you’ve checked your backup.
4. **Going back:** Use a trusted earlier build with a separate **copy of its matching pre-upgrade library**. Open that copy with `--db`, check a known bookmark and history, and leave the newer library untouched. If the database version is unsupported, stop. Don’t force a downgrade or send queued changes from both copies.

[What still needs Windows testing](Readiness.md#windows-checks) · [Prepare a redacted report](Troubleshooting.md#report-a-problem)

# Open MiruSync on Windows

Have the portable ZIP? Extract it, open **mirusync.exe** and try a local episode. You don’t need Rust, a player or a SIMKL account.

> **Windows x64 · unsigned tracking preview.** This is not an installer. Only use a package from a source you trust. If Windows blocks it, stop and check the build with the distributor. Don’t turn off protection.

## Unzip the preview

1. In File Explorer, right-click `MiruSync-Windows-x64-preview.zip` and choose **Extract All**. Use a new, private folder you can write to. If your GitHub Actions download holds another ZIP, extract that outer file first.
2. Open the extracted folder. You should see **mirusync.exe**, `miru-tool.exe` and `miru-bridge.exe` together with the build notes and checksums. Keep them together. The tool and bridge are command-line helpers, not the desktop app.
3. Open `BUILD.md` as text. Compare **Source commit** with the exact revision supplied with your download. Two different previews can share the same ZIP name. If you see `Cargo.toml` instead of the app, you have [source code](Getting-Started.md), not a Windows package.

## Check package

The tracking preview contains the three programs above, `BUILD.md`, `README.md`, `STATUS.md`, `LICENSE-GPUI`, `watchlist-review.json` and `SHA256SUMS`. The last file lists the SHA-256 hashes for the other eight.

A match checks **consistency only**. A modified package could include a modified manifest. Verify the ZIP against a separately trusted digest when provided. In PowerShell in the download folder:

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath ".\MiruSync-Windows-x64-preview.zip" | Format-List Hash
```

Compare the entire hash for the **same ZIP**, not the outer Actions download. Stop on any mismatch. For missing files or an older preview, [check the package](Troubleshooting.md#portable-zip) before launching.

## First run

**First time on this PC?** Double-click **mirusync.exe** in the extracted folder to open the [default local library](Privacy.md#find-the-database). It lives outside the ZIP. Unpacking another preview does not isolate your library.

**Already have a library, or just testing?** Instead, open PowerShell in the newly extracted folder and run the command below. Use a new filename if `preview.sqlite` already exists. Keep using this exact command and folder to reopen the same test library.

```powershell
.\mirusync.exe --db .\preview.sqlite
```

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

## Preview a watchlist

This optional PowerShell example runs in the extracted tracking preview folder. It reads the included **synthetic** file, not your library.

```powershell
.\miru-bridge.exe snapshot-preview .\watchlist-review.json
```

Look for `offline_review`, **Synthetic Series** and **Synthetic Film**. A possible removal is a review item, not a deletion. This does not sign in, contact SIMKL or change your list. [Local tracking, API access and the website](SIMKL.md#three-separate-states) are separate.

[What still needs Windows testing](Readiness.md#windows-checks) · [Prepare a redacted report](Troubleshooting.md#report-a-problem)

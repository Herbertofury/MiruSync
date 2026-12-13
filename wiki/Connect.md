# Track one browser video

MiruSync Connect records **playback events**, not the video. You choose one loaded video, give it a title and save the observations. Replay the file into a separate local library. Nothing is automatically sent to a provider.

> **Chromium development preview.** The popup, recorder and native replay have been exercised together with a simulated extension transport. That doesn't establish a successful installation in Chrome, Opera GX or Firefox, or support for a specific streaming site.

## Load the preview

1. In a dedicated test profile, open the browser's extension management page. Use its unpacked-extension loader if available. Select `extensions/mirusync-connect/extension/` in the source checkout, or the extracted package folder that directly contains `manifest.json`.
2. Open a normal HTTP or HTTPS page you control with a short, non-sensitive video. Use a video in the main page with a known length. Private tabs, live streams, encrypted media and players inside embedded frames are not supported by this path.
3. Open **MiruSync Connect** on that tab and check the displayed site. If it's the wrong site, stop here. The extension requests access to the active tab and script execution, not permanent access to every page.

## Record and save

1. Select **Find videos here**. Use duration, size and video number to identify the right one. If it's missing, wait for it to load, then choose **Refresh videos**.
2. Enter a plain title such as `Garden Signal S01E03`, not a link. Choose **Record this video only** and start playback. You can close the popup while the video plays.
3. Reopen the popup on the same tab. Select **Stop & review**, or let the video finish. Check the event count, then choose **Save observations (.jsonl)**. Confirm the file is on disk **before** leaving or closing the page.
4. If you no longer need the in-tab recording, choose **Discard recording** and **Discard now**. This does not remove a file you already saved.

Record each episode separately. Don't rely on automatic title changes or ad detection. A changing page can discard the unsaved recording; a different episode inside one continuous stream can contaminate it.

## Replay the observations

Run in PowerShell from the complete source checkout. Enter the path to the saved file, without surrounding quotation marks. Use a fresh test database; replay updates that database.

```powershell
$events = Read-Host "Path to the downloaded JSONL file"
$db = Join-Path $env:TEMP ("connect-" + [guid]::NewGuid() + ".sqlite3")
cargo run --locked -p miru-tool -- replay "$db" "$events"
cargo run --locked -p miru-tool -- list "$db"
cargo run --locked -p miru-desktop -- --db "$db"
```

Look for your title. Compare **position** with **actually viewed**. If you skipped to the credits, the numbers should differ. [How MiruCore counts time](Coverage.md) explains why.

## If something looks wrong

| Symptom | Next step |
| --- | --- |
| Unavailable on this tab | Use an ordinary, non-private test page. Don't change security settings to force access. |
| No supported video | Confirm the video has loaded in the main document and has a finite duration. |
| No playback to export | Start a new test and let an eligible video play before stopping. |
| The export is missing | Check the browser's downloads before clearing the tab. A download request alone does not confirm a saved file. |
| The wrong episode appeared | Start a fresh recording and recheck the title. Keep that test library separate from your own. |

The file contains viewing times, the title you chose, recording identifier and playback details. Keep it private. Don't post it as a bug attachment. [Extension implementation and test boundaries](../extensions/mirusync-connect/README.md) · [Compatibility](Support-Matrix.md#streaming-sites)

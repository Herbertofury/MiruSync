# MiruSync Connect · opt-in video recorder

This Chromium Manifest V3 **development preview** exports local playback observations for [MiruCore](../../crates/miru-core) via [miru-tool](../../crates/miru-tool). It does not send events to a provider, change an account, or automatically update a desktop library. It does not download or capture the video itself.

## Try a disposable session

1. Use a separate test profile and a non-sensitive, ordinary HTML video on an HTTP or HTTPS page you control. In a Chromium browser with extension development support, load the **extension/** directory as unpacked. If you received the preview ZIP, extract it and select the directory that directly contains **manifest.json**.
2. Open **MiruSync Connect** on the video tab. Check the displayed origin. Choose **Find videos here** and select a loaded, finite video by its number, size and duration.
3. Type a plain title such as **Tidal Archive S02E05**. Don't paste a link, path or account details. Choose **Record this video only** and play the video. The popup can close while playback continues.
4. Reopen Connect on that tab. Select **Stop & review** or let the video end. Save the JSONL observation file **before leaving or closing the tab**. The recording is temporary. Check the downloaded file before choosing **Discard recording**.
5. From the repository root, with the pinned Rust toolchain, point the replay command at the downloaded JSONL and a **new disposable database**. Example for a file in the working directory:

```sh
cargo run --locked -p miru-tool -- replay connect-preview.sqlite mirusync-playback.jsonl
cargo run --locked -p miru-tool -- list connect-preview.sqlite
cargo run --locked -p miru-desktop -- --db connect-preview.sqlite
```

The native engine decides what time counted toward completion, not the extension's last reported playback position. An export can contain the title you entered, a random recording identifier, timestamps, rate, duration, position and state. Keep it private. The extension does not add the page title, hostname, media URL, cookies or account identifiers to the export.

## Scope

- Requests only [activeTab](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab) and [scripting](https://developer.chrome.com/docs/extensions/reference/api/scripting). No ongoing site grants, always-on scripts, worker, polling loop or network transport. The popup addresses the selected top document by ID and the recorder checks its origin. Private tabs are excluded.
- Reads the selected HTML video through normal media events. Use a fresh recording when a title changes. A source, document address, or duration change ends the old recording on its next event or status check. A full navigation discards unsaved evidence.
- Only one selected video per document. No embedded frame or live-stream support, no ad/episode classifier and no DRM integration. Do not use for pages that mix ads, previews or episodes in one unchanged media stream. The generic adapter cannot reliably distinguish them.
- No specific site, Chrome/Opera GX installation, Firefox support, native messaging, live account delivery or store distribution is claimed. Browser installation and actual permission grants require separate target-browser verification.

## Reproduce the checks

From the repository root:

```sh
node --test extensions/mirusync-connect/tests/observer.test.cjs
cargo build --locked -p miru-tool
python extensions/mirusync-connect/tests/browser.py --tool target/debug/miru-tool
python extensions/mirusync-connect/package.py MiruSync-Connect-preview.zip
```

Use Node 22+, Python 3.10+, FFmpeg with libvpx and Python Playwright with Chromium. Pass `--chromium PATH` to select a browser. On Windows, use the compiled `miru-tool.exe` path.

The browser check serves a generated 10-second WebM from loopback. It uses real media events, the production popup and recorder, a file download, Rust replay, and SQLite readback. The fixture substitutes Chrome's extension API boundary; **this is not a full installed-extension test**. For an installation check, repeat the disposable session above, verify that a second tab has no recording, stop/clear it, navigate away and confirm no recording follows. The ZIP builder refuses overwrites and unexpected source files. It includes only the unpacked extension, never the transport fixture.

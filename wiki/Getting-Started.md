# Try a local library

Have a Windows installer or portable ZIP? [Start on Windows](Windows-Preview.md) instead. The steps below build from source without an account or a media player. Put your first title in a separate database so you can check that it survives a restart.

## Before you start

Use the complete development checkout, not just the Wiki or a copy of the project hub. Open a terminal in the folder containing `Cargo.toml`, `Cargo.lock` and `rust-toolchain.toml`. This is a source build. You'll need [Rust with rustup](https://rustup.rs/), a native build toolchain and network access for dependencies on the first build. On Windows use the MSVC C++ build tools and Windows SDK. The graphical app also needs a working desktop session.

## Windows quick start

In **PowerShell**, create a unique test folder and add one invented title. Keep this terminal open for the following commands.

```powershell
$work = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
$db = Join-Path $work.FullName "library.sqlite3"
cargo run --locked -p miru-tool -- add "$db" "Aerial River S01E03"
cargo run --locked -p miru-tool -- list "$db"
```

Look for your title with no viewing credit. Adding a title shouldn't mark it watched. Keep the value of `$db` if you want to return to this test later.

## Open the native app

Use the **same** database to inspect the title. The listing runs after the desktop closes.

```powershell
cargo run --locked -p miru-desktop -- --db "$db"
cargo run --locked -p miru-tool -- list "$db"
```

Try these checks before you close the window:

1. Press **Ctrl+F**, search for `Aerial River` and select the result. Make sure the season and episode are correct before you move on.
2. Choose the pencil beside **Playback position**. Enter `7:05` and save it. You should see the new bookmark without gaining seven minutes of viewing credit.
3. Select the star, open **Favorites**, and check that the same title appears. **Mark watched** changes the local flag. **Mark unwatched** reverses it without deleting provider history.
4. Use **Ctrl+N** to add a second title such as `Harbor Light (2025)`. To fix a match, choose **Correct identification** and keep the intended year or episode in the revised name. Use **Ctrl+R** to refresh.
5. Close the app with **Ctrl+Q**. After the listing command completes, reopen it with the same `--db` path and check the star and bookmark.

If the window won't open, try the command-line example alone. It doesn't require a graphical session. [Find the failing step](Troubleshooting.md).

## Correct a title or start a rewatch

These controls belong to the updated native source preview. A prior package may not include them.

- Select a title with the arrow keys. Use **Home** or **End** to jump to the first or last item. **Playing now** is live playback, not the whole list of unfinished titles.
- If the title is right but its category is wrong, select the category in its details and choose **Movie**, **TV**, **Anime** or **Unclassified**. To correct the title or episode instead, use **Correct identification**.
- To pause observation of just this title, choose **Exclude from tracking**. Reverse it with **Allow title tracking**. That doesn't remove your old history.
- For a title with previous progress, **Start a rewatch** offers **Cancel** or **Start over**. Starting over resets this pass to zero; earlier history stays in the library. To undo a mistaken completion without starting a new pass, choose **Mark unwatched** instead.

## Check playback on Windows

For the desktop controls, see [Media players](Windows-Preview.md#try-a-player). Use one tracker at a time. This is an **experimental** command-line player test, not a guarantee that a particular player exposes usable data. Start a non-private test clip. List the sessions, copy one exact player ID, and keep the listener running only during the test.

```powershell
cargo run --locked -p miru-tool -- players
$player = Read-Host "Exact player ID"
cargo run --locked -p miru-tool -- watch "$db" "$player"
```

Press **Ctrl+C** in the tracker terminal to stop the listener. Closing the desktop alone does not stop it. Run the earlier `list` command to check the title, position and viewed percentage. An ID alone doesn't prove that the player reports timing or even the correct episode. [Check support](Support-Matrix.md).

## Try one local file on Linux

Use the Unix mpv adapter with one selected clip. Install mpv, FFmpeg and ffprobe first. From Bash in a desktop session, create the synthetic 16-second video, play it and inspect the local result:

```sh
work=$(mktemp -d)
clip="$work/MiruSync.fixture.S01E01.mp4"
bash scripts/make-playback-fixture.sh "$clip"
cargo run --locked -p miru-tool -- mpv "$work/library.sqlite3" "$clip"
cargo run --locked -p miru-tool -- list "$work/library.sqlite3"
```

Let the clip play without seeking. Look for an episode marked watched. This launches a separate mpv instance with an isolated configuration. It doesn't attach to your existing player, listen for other files or update a provider. For a host without a display, use the headless tests in [the adapter guide](../crates/miru-detection/README.md).

## Reproduce the offline check

With Bash on a supported source-build host, run this from the workspace root:

```sh
cargo build --locked -p miru-tool
bash scripts/smoke-offline.sh
```

The script creates a disposable database and plays back **synthetic observations**. It checks the 50% boundary, persistence across commands and duplicate playback. It doesn't drive a media player or contact a provider.

[Next: How viewing credit works](Coverage.md) · [Where the database lives](Privacy.md)

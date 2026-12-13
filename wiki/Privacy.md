# Keep your library private

A library can reveal what you watch even without a connected account. Use invented titles for tests and keep your actual database out of shared folders, screenshots and bug reports.

## Find the database

The desktop's explicit `--db` path is the simplest way to choose a test file. Otherwise check `MIRUSYNC_DB`, then the default for your OS. The command-line tool takes a database path directly for library commands.

| Platform | Default desktop path |
| --- | --- |
| Windows | `%LOCALAPPDATA%\MiruSync\library.sqlite3` |
| Linux | `$XDG_DATA_HOME/MiruSync/library.sqlite3` or `~/.local/share/MiruSync/library.sqlite3` |
| macOS | `~/Library/Application Support/MiruSync/library.sqlite3` |

These are storage locations, not a statement that the desktop or player adapters have been tested on all three systems. Keep the file on a private local volume. Don't assume it has application-level encryption.

## Program files and personal data

On Windows, Setup is designed to put the **program** in `%LOCALAPPDATA%\Programs\MiruSync`. The **data** normally lives in `%LOCALAPPDATA%\MiruSync`. These are different folders. Two installations can open the same database. A custom `--db` path, including a test file in a portable folder, may be somewhere else entirely.

A MiruBrowse build can also create a separate website profile under `%LOCALAPPDATA%\MiruSync\MiruBrowse\SIMKL`. That profile is not a library backup or a SIMKL API grant. Keep it out of support attachments. [Before removing or changing builds](Windows-Preview.md#uninstall-or-go-back), identify the actual library path and keep a private copy.

## Test a backup and restore

In PowerShell with the [disposable library](Getting-Started.md#windows-quick-start), choose two **unused** destinations. These commands are for a build whose `miru-tool --help` lists `backup` and `restore`.

```powershell
$snapshot = Join-Path $work.FullName "saved.sqlite3"
$restored = Join-Path $work.FullName "restored.sqlite3"
cargo run --locked -p miru-tool -- backup "$db" "$snapshot"
cargo run --locked -p miru-tool -- restore "$snapshot" "$restored"
cargo run --locked -p miru-tool -- list "$restored"
```

Compare a known item with the original. Open the copy using `--db "$restored"` to check bookmarks and favorites without replacing your current library. If a destination or its SQLite journal already exists, pick a completely new path. The snapshot includes the local library and history, **not** live player sessions, credentials or the provider queue. Keep it private. The snapshot retains the local library ID. Never send provider updates from both the original library and its restored copy.

## Keep a separate archive

1. Choose **Stop tracking** if active and quit MiruSync. Use **Ctrl+C** for any independent command-line listener. Close other processes using that database.
2. Copy the database, its **adjacent .simkl.sqlite3 queue** if present, and any matching SQLite journal, WAL and SHM files together to a new private folder. Keep the original unchanged. Don't copy just the main file from an active library.
3. Check a second copy with `miru-tool list` using the **copy's path**. Keep one untouched backup. Inspect a known title, progress and watched state. Never test a restore by overwriting your only good copy.

A queue can tie an account number to a title ID and pending actions. Keep it private. After restoring, [inspect the account and delivery states](SIMKL.md#what-counts-as-success) before authorizing any new request. A browser profile, a saved link and a queued watch are not sign-in credentials for the bridge.

This is a manual precaution, not a claim of automatic backups or a version migration guarantee. See [SQLite's guidance on copying databases](https://www.sqlite.org/howtocorrupt.html).

## What never goes in a report

Exclude authorization links, codes, tokens, cookies, private player IDs, full paths, database files, provider exports and personal watch history. Even a command-line listing can expose titles. Reproduce with a new library and share only the minimum redacted steps.

[Safe troubleshooting](Troubleshooting.md#report-a-problem) · [Provider boundaries](SIMKL.md)

# MiruSync for Windows x64

Choose **Setup** for a Start menu shortcut and an entry under **Settings → Apps →
Installed apps**. Use the portable ZIP instead if you do not want installation.
Both distributions use the same per-user library by default.

1. Verify the installer against the **release** checksum before running it.
   The portable package's internal `SHA256SUMS` covers its payload, not Setup.
2. Close MiruSync and its command-line tools. Run Setup as the intended user.
   Use the default `%LOCALAPPDATA%\Programs\MiruSync` or a dedicated empty
   directory. Open **MiruSync** from Start and choose **Add media**.
3. For an upgrade, close the app and run the newer Setup in the same folder.
   Uninstall through **Installed apps**. Uninstall does not erase the default
   database at `%LOCALAPPDATA%\MiruSync\library.sqlite3`, its sidecars, or the
   separate WebView2 site data under `%LOCALAPPDATA%\MiruSync\MiruBrowse\SIMKL`.
   A custom `--db` or `MIRUSYNC_DB` path is not an installer input.

## Requirements

Windows 11 x64 is the target. The minimum check, Windows build 17763, is the
[media-session API floor](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager),
not a Windows 10 compatibility certification. This installer targets native x64
Windows only. It does not change machine policy, add startup items, start
tracking, sign in or install prerequisites.

- **Required:** current [Microsoft Visual C++ v14 Redistributable, x64](https://aka.ms/vc14/vc_redist.x64.exe).
  Setup checks for both native runtime DLLs before copying files. Presence alone
  does not guarantee a compatible version. If a runtime error occurs, install or
  repair the [latest supported version](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)
  and retry.
- **Optional:** [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
  Setup checks the [machine and current-user registrations](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
  for the Ready page. MiruBrowse checks the runtime again on use. If unavailable,
  choose **Open in system browser**. The local library does not require WebView2.

## Build and verify

Use the pinned [Inno Setup 7.1.1 x64 compiler](https://github.com/jrsoftware/issrc/releases/tag/is-7_1_1).
Verify its [Pyrsys B.V. signature](https://jrsoftware.org/inno-setup/downloads/verify)
and SHA-256 `8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0`
before installing the toolchain. That signature does **not** sign MiruSync.

From the repository root, with the verified Windows x64 portable payload staged
in a clean directory and ISCC available in PowerShell:

```powershell
$stage = (Resolve-Path 'dist-release\stage').Path
$out = (New-Item -ItemType Directory -Force 'dist\installers').FullName
& ISCC.exe "/DSourceDir=$stage" "/DOutputDir=$out" "/DAppVersion=0.1.0" 'packaging\windows\MiruSync.iss'
if ($LASTEXITCODE) { throw "ISCC failed: $LASTEXITCODE" }
Get-FileHash -Algorithm SHA256 (Join-Path $out 'MiruSync-0.1.0-Windows-x64-Setup.exe')
```

Only the nine named files in `[Files]` belong in the payload. Check their hashes,
the three PE machine types and `BUILD.md` against the exact release source. Keep
the [AppId](https://jrsoftware.org/ishelp/topic_setup_appid.htm), per-user scope,
64-bit install mode and uninstall log stable across upgrades.

Use a disposable Windows user for acceptance: install to a fresh directory
containing spaces, verify every file and the Start shortcut, launch against a
throwaway database, close, reinstall and uninstall. Verify the shortcut and
uninstall entry disappear, packaged files are gone, and sentinel library,
profile and unrelated files are unchanged. Check the missing-runtime messages
on disposable images, not by removing system DLLs from a working PC. A compile
or a silent install alone is not proof of interactive playback or WebView2.

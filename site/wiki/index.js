window.miruGuide = [
  [
    "index.html",
    "Field guide",
    "MiruSync field guide",
    "Welcome to the MiruSync wiki! Track what you actually watched. A jump to the credits moves your bookmark, not your watch history. Windows v0.1.1 · Prerelease. Try a disposable local library without signing in. See what was tested before relying on player detection or live sync."
  ],
  [
    "index.html#pick-a-starting-point",
    "Field guide",
    "Pick a starting point",
    "Start on Windows · Choose Setup or Portable, check the file and save your first episode. Build from source · Start a separate library from the repository. Understand the 50% rule · See what pauses, rewinds and seeks count toward an episode. Check a player or service · Find out where a live test is still needed. Understand SIMKL · Check what stays local and what needs an account. Fix a problem · Check startup, a missing episode or the wrong library. Watching anime? Match one episode before you queue it. A second season doesn’t always mean the numbering continues. For one video in a browser, try Connect's opt-in recording and replay . It saves an observation file, not the video itself. For a specific player, account or website, look up the evidence . Check the exact platform and test conditions."
  ],
  [
    "index.html#trust-and-privacy",
    "Field guide",
    "Trust and privacy",
    "A local Watched label tells you about one movie or episode. It does not confirm a remote update or complete an entire series. How SIMKL differs · Protect your library Switching versions? Back up first , then uninstall or go back without removing your data."
  ],
  [
    "index.html#under-the-hood",
    "Field guide",
    "Under the hood",
    "Follow an observation from a player to the local database. See how benchmarks work and what still needs verification . MiruSync · Watch Anywhere. Sync Everywhere. · Source repository"
  ],
  [
    "Windows-Preview.html",
    "Windows preview",
    "Open MiruSync on Windows",
    "Choose Setup for a Start menu shortcut or Portable to run from a folder. Your first episode needs no account, media player or Rust installation. Windows 11 x64 is the target. These are preview instructions, not a claim of stable support. Use only files supplied with the build you chose. If Windows blocks one, stop and check its origin. Don’t disable protection."
  ],
  [
    "Windows-Preview.html#choose-a-download",
    "Windows preview",
    "Choose a download",
    "Choose one unsigned Windows x64 package from the v0.1.1 prerelease : MiruSync-0.1.1-Windows-x64-Setup.exe · Install for this user MiruSync-0.1.1-Windows-x64-Portable.zip · Run from a folder Already use MiruSync? Stop tracking, quit the app and back up the library before changing versions. Setup and Portable normally use the same library for your Windows account. To check a download, open the folder in File Explorer, type powershell in the address bar and press Enter. Run this command, then enter the exact filename, including the extension, without quotes: Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host \"Downloaded filename\") | Select-Object -ExpandProperty Hash Compare all 64 characters with the line for that file in v0.1.1 SHA256SUMS . This is the download list, not the manifest inside the ZIP. Stop on any difference. See what the Windows run checked ."
  ],
  [
    "Windows-Preview.html#install-mirusync",
    "Windows preview",
    "Install MiruSync",
    "Open the Setup.exe file for your version. Setup is designed for the current user, without administrator rights. If asked to elevate, stop and verify the package. Keep the default program location, %LOCALAPPDATA%\\Programs\\MiruSync . Don’t choose your library folder. Finish setup. For a new library, open Start → MiruSync . To protect an existing library, skip automatic launch if offered and use the separate test path below."
  ],
  [
    "Windows-Preview.html#unzip-the-preview",
    "Windows preview",
    "Unzip the preview",
    "Right-click the portable ZIP and choose Extract All . Use a new, private folder you can write to. For older GitHub Actions downloads, extract the outer archive first if it contains another ZIP. Open the extracted folder. Keep mirusync.exe , miru-tool.exe , miru-bridge.exe and the supporting files together. Only mirusync.exe opens the desktop. If you see Cargo.toml instead, you have source code . If supplied, open BUILD.md as text and compare Source commit with your download details. The earlier unsigned MiruSync-Windows-x64-preview.zip can have different contents under the same name. Don’t mix files from different builds."
  ],
  [
    "Windows-Preview.html#check-package",
    "Windows preview",
    "Check package",
    "For the nine original files in the v0.1.1 Portable ZIP or the earlier d1c45fa preview. The three programs above come with BUILD.md , README.md , STATUS.md , LICENSE-GPUI , watchlist-review.json and SHA256SUMS . The last file lists the hashes of the other eight. This check does not apply to an installer or a different file layout. A match checks internal consistency, not the publisher. A modified package could include a modified manifest. Check the original download separately. For missing or changed files, stop before opening ."
  ],
  [
    "Windows-Preview.html#first-run",
    "Windows preview",
    "First run",
    "New to MiruSync? Launch from Start after Setup, or double-click mirusync.exe in the extracted portable folder. By default, your library lives in %LOCALAPPDATA%\\MiruSync , not beside the program. Already have a library, or just testing? Instead, open PowerShell in the folder containing mirusync.exe . This example makes a fresh database outside the program folder. Keep the terminal open. To reopen that same test, repeat only the last line. $db = Join-Path $env:LOCALAPPDATA (\"MiruSync-test-\" + [guid]::NewGuid() + \".sqlite3\") $db .\\mirusync.exe --db \"$db\" If you started an older preview with .\\mirusync.exe --db .\\preview.sqlite , run that exact command from the original folder to reopen it. Don’t create a new database to recover a missing title. Choose Add media (Ctrl+N). Type Aerial River S01E03 . Check the suggested episode, then select Add to library . Expect Not watched . Select the pencil by Playback position , enter 7:05 and select Save . Actually viewed should stay at zero. A bookmark isn’t viewing credit. Choose Mark watched . Open Watch history (Ctrl+H) and find Marked watched for that episode. Open its row to return to the title. Quit with Ctrl+Q. Reopen using the same method. Search for Aerial River with Ctrl+F. Look for episode 3, the bookmark and the watched flag. Choose Mark unwatched to reverse the flag without erasing the history. To try filenames instead, choose Files (Ctrl+O), select one or more test videos and review the matches. Uncheck incorrect ones before Add selected to library , or choose Cancel . Importing a filename doesn’t play it."
  ],
  [
    "Windows-Preview.html#try-a-player",
    "Windows preview",
    "Try a player",
    "Experimental on Windows. Use a non-private test clip in a standalone player, not your browser. App-level tracking can include private tabs. Don’t run a second tracker during this test. Start playback. Open Media players (Ctrl+P) and choose Find players . This lists app IDs, not titles. If nothing appears, try Find again . Not every player supplies timing . Select only the intended app. Choose Track selected apps , then Back to library . If paused, first choose Resume tracking . Returning to the library does not stop tracking. Check Playing now , the episode and the viewed time. Pause, then skip forward. The skipped interval should not count. If the wrong title appears, stop rather than correcting a different episode. Press Ctrl+P, choose Stop tracking and wait for Desktop tracking off . Check the local record in Watch history . An independent command-line listener needs its own Ctrl+C. Capture a Windows trial to check the exact build, player, viewing credit and saved event without signing in."
  ],
  [
    "Windows-Preview.html#browse-simkl",
    "Windows preview",
    "Browse SIMKL",
    "In builds with MiruBrowse , select a title and press Ctrl+B. Open a public page or use your system browser. For anime, check the title ID and episode before trusting the destination. Neither opening nor saving a link authorizes account sync. The earlier d1c45fa ZIP has no MiruBrowse panel."
  ],
  [
    "Windows-Preview.html#preview-a-watchlist",
    "Windows preview",
    "Preview a watchlist",
    "In a portable build with watchlist-review.json , run this optional example in PowerShell from the extracted folder. It reads the included synthetic file, not your library. .\\miru-bridge.exe snapshot-preview .\\watchlist-review.json Look for offline_review , Synthetic Series and Synthetic Film . A possible removal is a review item, not a deletion. This does not sign in, contact SIMKL or change your list. Local tracking, API access and the website are separate."
  ],
  [
    "Windows-Preview.html#uninstall-or-go-back",
    "Windows preview",
    "Uninstall or go back",
    "Stop tracking, quit MiruSync and close any separate listeners. Save a private backup , including any custom database and adjacent queue. Keep the pre-upgrade backup separate. Installed: In Windows Settings , open Apps → Installed apps → MiruSync → … → Uninstall . Setup is intended to remove program files and shortcuts, not your library . Verify your data remains. Never delete %LOCALAPPDATA%\\MiruSync to uninstall. Portable: No uninstaller is needed. Set the extracted folder aside. It may contain preview.sqlite or another custom database. Don’t discard it until you’ve checked your backup. Going back: Use a trusted earlier build with a separate copy of its matching pre-upgrade library . Open that copy with --db , check a known bookmark and history, and leave the newer library untouched. If the database version is unsupported, stop. Don’t force a downgrade or send queued changes from both copies. What still needs Windows testing · Prepare a redacted report"
  ],
  [
    "Getting-Started.html",
    "Build from source",
    "Try a local library",
    "Have a Windows installer or portable ZIP? Start on Windows instead. The steps below build from source without an account or a media player. Put your first title in a separate database so you can check that it survives a restart."
  ],
  [
    "Getting-Started.html#before-you-start",
    "Build from source",
    "Before you start",
    "Use the complete development checkout, not just the Wiki or a copy of the project hub. Open a terminal in the folder containing Cargo.toml , Cargo.lock and rust-toolchain.toml . This is a source build. You'll need Rust with rustup , a native build toolchain and network access for dependencies on the first build. On Windows use the MSVC C++ build tools and Windows SDK. The graphical app also needs a working desktop session."
  ],
  [
    "Getting-Started.html#windows-quick-start",
    "Build from source",
    "Windows quick start",
    "In PowerShell , create a unique test folder and add one invented title. Keep this terminal open for the following commands. $work = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString())) $db = Join-Path $work.FullName \"library.sqlite3\" cargo run --locked -p miru-tool -- add \"$db\" \"Aerial River S01E03\" cargo run --locked -p miru-tool -- list \"$db\" Look for your title with no viewing credit. Adding a title shouldn't mark it watched. Keep the value of $db if you want to return to this test later."
  ],
  [
    "Getting-Started.html#open-the-native-app",
    "Build from source",
    "Open the native app",
    "Use the same database to inspect the title. The listing runs after the desktop closes. cargo run --locked -p miru-desktop -- --db \"$db\" cargo run --locked -p miru-tool -- list \"$db\" Try these checks before you close the window: Press Ctrl+F , search for Aerial River and select the result. Make sure the season and episode are correct before you move on. Choose the pencil beside Playback position . Enter 7:05 and save it. You should see the new bookmark without gaining seven minutes of viewing credit. Select the star, open Favorites , and check that the same title appears. Mark watched changes the local flag. Mark unwatched reverses it without deleting provider history. Use Ctrl+N to add a second title such as Harbor Light (2025) . To fix a match, choose Correct identification and keep the intended year or episode in the revised name. Use Ctrl+R to refresh. Close the app with Ctrl+Q . After the listing command completes, reopen it with the same --db path and check the star and bookmark. If the window won't open, try the command-line example alone. It doesn't require a graphical session. Find the failing step ."
  ],
  [
    "Getting-Started.html#correct-a-title-or-start-a-rewatch",
    "Build from source",
    "Correct a title or start a rewatch",
    "These controls belong to the updated native source preview. A prior package may not include them. Select a title with the arrow keys. Use Home or End to jump to the first or last item. Playing now is live playback, not the whole list of unfinished titles. If the title is right but its category is wrong, select the category in its details and choose Movie , TV , Anime or Unclassified . To correct the title or episode instead, use Correct identification . To pause observation of just this title, choose Exclude from tracking . Reverse it with Allow title tracking . That doesn't remove your old history. For a title with previous progress, Start a rewatch offers Cancel or Start over . Starting over resets this pass to zero; earlier history stays in the library. To undo a mistaken completion without starting a new pass, choose Mark unwatched instead."
  ],
  [
    "Getting-Started.html#check-playback-on-windows",
    "Build from source",
    "Check playback on Windows",
    "For the desktop controls, see Media players . Use one tracker at a time. This is an experimental command-line player test, not a guarantee that a particular player exposes usable data. Start a non-private test clip. List the sessions, copy one exact player ID, and keep the listener running only during the test. cargo run --locked -p miru-tool -- players $player = Read-Host \"Exact player ID\" cargo run --locked -p miru-tool -- watch \"$db\" \"$player\" Press Ctrl+C in the tracker terminal to stop the listener. Closing the desktop alone does not stop it. Run the earlier list command to check the title, position and viewed percentage. An ID alone doesn't prove that the player reports timing or even the correct episode. Check support ."
  ],
  [
    "Getting-Started.html#try-one-local-file-on-linux",
    "Build from source",
    "Try one local file on Linux",
    "Use the Unix mpv adapter with one selected clip. Install mpv, FFmpeg and ffprobe first. From Bash in a desktop session, create the synthetic 16-second video, play it and inspect the local result: work=$(mktemp -d) clip=\"$work/MiruSync.fixture.S01E01.mp4\" bash scripts/make-playback-fixture.sh \"$clip\" cargo run --locked -p miru-tool -- mpv \"$work/library.sqlite3\" \"$clip\" cargo run --locked -p miru-tool -- list \"$work/library.sqlite3\" Let the clip play without seeking. Look for an episode marked watched. This launches a separate mpv instance with an isolated configuration. It doesn't attach to your existing player, listen for other files or update a provider. For a host without a display, use the headless tests in the adapter guide ."
  ],
  [
    "Getting-Started.html#reproduce-the-offline-check",
    "Build from source",
    "Reproduce the offline check",
    "With Bash on a supported source-build host, run this from the workspace root: cargo build --locked -p miru-tool bash scripts/smoke-offline.sh The script creates a disposable database and plays back synthetic observations . It checks the 50% boundary, persistence across commands and duplicate playback. It doesn't drive a media player or contact a provider. Next: How viewing credit works · Where the database lives"
  ],
  [
    "Coverage.html",
    "Viewing credit",
    "Why a seek isn't a watch",
    "The default target is 50% of the distinct media you played . A bookmark records where to resume. Those two numbers can be very different."
  ],
  [
    "Coverage.html#a-24-minute-episode",
    "Viewing credit",
    "A 24-minute episode",
    "Action Position Unique time Play the first 8 minutes 08:00 8 min Replay minutes 4 through 8 08:00 8 min Jump from minute 8 to minute 20 20:00 8 min Play the final 4 minutes 24:00 12 min Only the last step reaches 50%. The intervals 0–8 and 20–24 count. The replay overlaps the first interval, so it adds nothing. Jumping to 20:00 skips twelve minutes; it doesn't earn them."
  ],
  [
    "Coverage.html#three-independent-questions",
    "Viewing credit",
    "Three independent questions",
    "Playing now? A player is actively reporting playback. Pause or stop changes that. Watching this title? An identified movie or episode started. The 50% rule isn't a delay before watching starts. Watched this episode? Distinct played intervals reached the configured percentage, or you marked it manually. You can keep playing after this point. It does not mean the whole series is complete. A player must provide enough evidence to distinguish a real span from a seek. Missing duration, buffering, a paused timestamp and repeated samples aren't grounds to infer completion. A bookmark alone isn't evidence of a new span."
  ],
  [
    "Coverage.html#change-the-threshold",
    "Viewing credit",
    "Change the threshold",
    "For the disposable Windows library in Getting started , try 75%: cargo run --locked -p miru-tool -- threshold \"$db\" 75 For that same 24-minute episode, the target would be 18 distinct minutes . The global setting accepts whole percentages from 1 to 100. If configured in the core, a source-specific setting takes precedence over a category setting, which takes precedence over the global value. A new observation, not editing the setting, triggers evaluation. Use 50 to restore the default. Don't assume that changing this value rewrites an earlier decision or changes a provider's own threshold."
  ],
  [
    "Coverage.html#local-versus-remote",
    "Viewing credit",
    "Local versus remote",
    "In the example above, the bookmark reaches 100% and the local credit reaches 50% . Neither tells you what SIMKL recorded. Local Watching is not a remote scrobble. Local Watched is not a provider receipt. Compare the two actions and check the exact episode ."
  ],
  [
    "Coverage.html#what-to-verify",
    "Viewing credit",
    "What to verify",
    "A real player test should cover repeated intervals, a large forward seek, a pause, a restart, a switch to another episode and two players. A fixture replay checks the local rule; it can't verify how a specific player reports progress. Player evidence · Local status versus SIMKL"
  ],
  [
    "Connect.html",
    "Browser video",
    "Track one browser video",
    "MiruSync Connect records playback events , not the video. You choose one loaded video, give it a title and save the observations. Replay the file into a separate local library. Nothing is automatically sent to a provider. Chromium development preview. The popup, recorder and native replay have been exercised together with a simulated extension transport. That doesn't establish a successful installation in Chrome, Opera GX or Firefox, or support for a specific streaming site."
  ],
  [
    "Connect.html#load-the-preview",
    "Browser video",
    "Load the preview",
    "In a dedicated test profile, open the browser's extension management page. Use its unpacked-extension loader if available. Select extensions/mirusync-connect/extension/ in the source checkout, or the extracted package folder that directly contains manifest.json . Open a normal HTTP or HTTPS page you control with a short, non-sensitive video. Use a video in the main page with a known length. Private tabs, live streams, encrypted media and players inside embedded frames are not supported by this path. Open MiruSync Connect on that tab and check the displayed site. If it's the wrong site, stop here. The extension requests access to the active tab and script execution, not permanent access to every page."
  ],
  [
    "Connect.html#record-and-save",
    "Browser video",
    "Record and save",
    "Select Find videos here . Use duration, size and video number to identify the right one. If it's missing, wait for it to load, then choose Refresh videos . Enter a plain title such as Garden Signal S01E03 , not a link. Choose Record this video only and start playback. You can close the popup while the video plays. Reopen the popup on the same tab. Select Stop & review , or let the video finish. Check the event count, then choose Save observations (.jsonl) . Confirm the file is on disk before leaving or closing the page. If you no longer need the in-tab recording, choose Discard recording and Discard now . This does not remove a file you already saved. Record each episode separately. Don't rely on automatic title changes or ad detection. A changing page can discard the unsaved recording; a different episode inside one continuous stream can contaminate it."
  ],
  [
    "Connect.html#replay-the-observations",
    "Browser video",
    "Replay the observations",
    "Run in PowerShell from the complete source checkout. Enter the path to the saved file, without surrounding quotation marks. Use a fresh test database; replay updates that database. $events = Read-Host \"Path to the downloaded JSONL file\" $db = Join-Path $env:TEMP (\"connect-\" + [guid]::NewGuid() + \".sqlite3\") cargo run --locked -p miru-tool -- replay \"$db\" \"$events\" cargo run --locked -p miru-tool -- list \"$db\" cargo run --locked -p miru-desktop -- --db \"$db\" Look for your title. Compare position with actually viewed . If you skipped to the credits, the numbers should differ. How MiruCore counts time explains why."
  ],
  [
    "Connect.html#if-something-looks-wrong",
    "Browser video",
    "If something looks wrong",
    "Symptom Next step Unavailable on this tab Use an ordinary, non-private test page. Don't change security settings to force access. No supported video Confirm the video has loaded in the main document and has a finite duration. No playback to export Start a new test and let an eligible video play before stopping. The export is missing Check the browser's downloads before clearing the tab. A download request alone does not confirm a saved file. The wrong episode appeared Start a fresh recording and recheck the title. Keep that test library separate from your own. The file contains viewing times, the title you chose, recording identifier and playback details. Keep it private. Don't post it as a bug attachment. Extension implementation and test boundaries · Compatibility"
  ],
  [
    "Support-Matrix.html",
    "Compatibility",
    "Check compatibility",
    "Windows 11 x64 is the primary target. These instructions do not qualify Windows 10, ARM64 or 32-bit builds. The local library and command-line replay are distinct from automatic detection, a provider write or a browser extension. A row here is not an installation recommendation. Look up a specific player, site or account to see exactly what was tested and what still needs proof."
  ],
  [
    "Support-Matrix.html#players",
    "Compatibility",
    "Players",
    "Experimental means an adapter exists but this exact combination still needs live playback evidence. Planned means don't rely on it in this preview. Source Current boundary Windows system media sessions (GSMTC) Experimental. Select the exact app with Media players or use the command line . VLC, PotPlayer, MPC-HC, MPC-BE, other Media Player Classic variants No per-player runtime certification. Test whether the player publishes a session, an identifiable title, position and duration. mpv on Linux One selected file . Headless playback on mpv 0.40.0 reached the default threshold in five synthetic tests. No background discovery or Windows mpv certification. Windows Media Player and Windows Media Player Legacy Separate targets. Neither app's session proves support for the other. Kodi, Plex, Jellyfin, Emby, Stremio Dedicated playback or server adapters are planned. A local player reporting a title isn't a server integration. Local and network files A player can expose metadata. No requirement to scan folders, mount shares or import your media for the offline test. Linux MPRIS and macOS media sessions Not certified here. A working library on an OS doesn't imply working detection. Check title, episode, paused status, seek handling and timing against what you see. If any field is wrong, isolate the failure before attempting provider sync."
  ],
  [
    "Support-Matrix.html#tracking-services",
    "Compatibility",
    "Tracking services",
    "Account Native account updates In-app website SIMKL v0.1.1 adds one supervised anime watch to the manual bridge. Live reads and writes are unverified. Public pages in MiruBrowse builds only. Windows WebView2 runtime behavior unverified. No embedded sign-in. Trakt, AniList, MyAnimeList Planned per provider Planned Kitsu, Anime-Planet, AniDB, Shikimori Capability review and integration pending Planned A service supporting a feature on its website does not prove an API supports it. Treat watch history, ratings, lists, favorites, notes, rewatch counts and account preferences as separate capabilities. No bulk account edits or history imports are part of this walkthrough."
  ],
  [
    "Support-Matrix.html#streaming-sites",
    "Compatibility",
    "Streaming sites",
    "MiruSync Connect offers a generic, manually selected HTML video export for offline replay. It has no site-specific episode identification or automatic account sync. A title in a system media session is not a verified site adapter. None of the following has a verified Connect-to-provider workflow in this preview. Site Site-specific tracking Account sync from site Crunchyroll Planned Not verified HIDIVE Planned Not verified Netflix Planned Not verified Hulu Planned Not verified Amazon Prime Video Planned Not verified Disney+ Planned Not verified Max Planned Not verified YouTube Planned Not verified Apple TV+ Planned Not verified Opera GX, other Chromium browsers and Firefox require separate extension and permission tests. Use only playback you can access normally. A provider website, an external browser extension and MiruBrowse are different integrations."
  ],
  [
    "Support-Matrix.html#how-to-qualify-a-row",
    "Compatibility",
    "How to qualify a row",
    "Record the operating system, exact player/site and browser versions, adapter version, build, synthetic or consented test title and date. Test start, pause, seek, next episode, restart and exit. For a provider, add a redacted readback of the same account and media ID. Windows checks · See release gates · Troubleshoot playback"
  ],
  [
    "Compatibility.html",
    "Evidence lookup",
    "Compatibility by target",
    "Check one player, website or account at a time. A Linux test does not certify Windows. Evidence snapshot: 2026-12-13 · Verification ledger · Quick compatibility guide designed · In scope. Not verified in use. fixture-tested · Partly tested with simulated or local inputs. verified-target · Tested with the real target, only as described."
  ],
  [
    "Compatibility.html#players-and-media-sources",
    "Evidence lookup",
    "Players and media sources",
    "Target Tested scope or goal Status VLC Windows 11 playback with the named player designed PotPlayer Windows 11 playback with the named player designed MPC-HC Windows 11 playback with the named player designed MPC-BE Windows 11 playback with the named player designed MPV Windows 11 playback with the named player designed MPV Linux x86-64, mpv 0.40.0, one synthetic 16 s clip, headless, default 50% verified-target Kodi Native player or server playback events designed Plex Native player or server playback events designed Jellyfin Native player or server playback events designed Emby Native player or server playback events designed Stremio Native player or server playback events designed Windows Media Player Windows 11 playback with the named player designed Windows Media Player Legacy Windows 11 playback with the named player designed Media Player Classic variants Windows 11 playback with the named player designed Local media files Windows 11 file playback and identity designed Network-hosted media A selected remote file played locally designed Browser-based playback Automatic browser playback tracking designed Next check: Verify the exact player build, file or server source, episode identity, pause, seek, restart, multiple players, threshold boundaries and final stop. A Windows app name alone proves none of these. Scope: T019, T020, T023, T024, T057, T083, T084, T085."
  ],
  [
    "Compatibility.html#system-media-sessions",
    "Evidence lookup",
    "System media sessions",
    "Target Tested scope or goal Status GSMTC Windows 11 system-session adapter, synthetic observations and target build fixture-tested MPRIS Linux system-wide session service designed macOS media sessions macOS system playback events designed Next check: Verify selected and unselected sources simultaneously on the named OS. Check real timing, player changes and observer shutdown. Scope: T019, T021, T057."
  ],
  [
    "Compatibility.html#tracking-accounts",
    "Evidence lookup",
    "Tracking accounts",
    "Target Tested scope or goal Status SIMKL One reviewed event and a single-item history check fixture-tested MyAnimeList Native account operations designed AniList Native account operations designed Kitsu Native account operations designed Anime-Planet Native account operations designed AniDB Native account operations designed Shikimori Native account operations designed Trakt Native account operations designed Next check: With explicit consent, check the correct account, episode identity, grant expiration, disconnection, retries and separate provider readback. Test each operation separately. Scope: T025, T026, T027, T028, T029, T030, T043, T044, T045, T046, T047, T086, T087, T088, T089, T090, T091, T122."
  ],
  [
    "Compatibility.html#provider-websites",
    "Evidence lookup",
    "Provider websites",
    "Target Tested scope or goal Status SIMKL In-app navigation and session restoration designed MyAnimeList In-app navigation and session restoration designed AniList In-app navigation and session restoration designed Kitsu In-app navigation and session restoration designed Anime-Planet In-app navigation and session restoration designed AniDB In-app navigation and session restoration designed Shikimori In-app navigation and session restoration designed Trakt In-app navigation and session restoration designed Next check: Exercise the real website on the target browser engine. Verify redirect behavior, persistent sessions, navigation and teardown. A native API response is not website evidence. Scope: T031, T032, T033, T034, T035, T036, T058, T124."
  ],
  [
    "Compatibility.html#browser-integration",
    "Evidence lookup",
    "Browser integration",
    "Target Tested scope or goal Status Chromium One selected HTML video, local JSONL export and Rust replay fixture-tested Opera GX Installed extension and real permission grants designed Firefox Installed extension and real permission grants designed Next check: Load the exact signed or unpacked extension build in the named browser. Verify permission prompts, selected-tab isolation, navigation and shutdown. Test native messaging separately from file replay. Scope: T022, T094, T095, T096, T098, T102, T123."
  ],
  [
    "Compatibility.html#streaming-websites",
    "Evidence lookup",
    "Streaming websites",
    "Target Tested scope or goal Status Crunchyroll Site-specific episode recognition and delivery designed HIDIVE Site-specific episode recognition and delivery designed Netflix Site-specific episode recognition and delivery designed Hulu Site-specific episode recognition and delivery designed Amazon Prime Video Site-specific episode recognition and delivery designed Disney+ Site-specific episode recognition and delivery designed Max Site-specific episode recognition and delivery designed YouTube Site-specific episode recognition and delivery designed Apple TV+ Site-specific episode recognition and delivery designed Next check: Use a permitted session on the named site. Check title and episode identity, ad exclusion, pause, seek, autoplay and selected-account readback. Repeat after layout changes. Scope: T092, T093, T097, T098, T099, T100, T101, T102, T120."
  ],
  [
    "Compatibility.html#linux-mpv",
    "Evidence lookup",
    "Linux mpv",
    "MPV · All five headless runs produced Watching and Watched for the intended episode. First watched credit was 8.000 to 8.153 seconds. Limits: Synthetic input, debug test and in-memory SQLite only. Final credit was short of 100%. No Windows, interactive desktop, website or provider result. crates/miru-detection/src/mpv.rs · fn real_mpv_to_sqlite() scripts/profile/README.md · Five consecutive runs Review the five measured runs ."
  ],
  [
    "Compatibility.html#windows-sessions",
    "Evidence lookup",
    "Windows sessions",
    "GSMTC · The adapter compiled for Windows, and local fixtures exercised the conversion of timeline and player events. Limits: No real Windows media-session runtime result or implied per-player qualification. project/STATUS.md · Windows session detection crates/miru-detection/src/session.rs · fn parallel_slots_and_track_changes_get_distinct_sessions() crates/miru-detection/src/lib.rs · fn disabled_or_fully_ignored_never_touches_the_backend()"
  ],
  [
    "Compatibility.html#simkl-bridge",
    "Evidence lookup",
    "SIMKL bridge",
    "SIMKL · Local fixtures exercised account-bound staging, callback and isolated TLS, response checks and single-episode verification. Limits: No personal authorization, live write, remote library convergence or full account management verified. project/STATUS.md · SIMKL crates/miru-bridge/src/auth/tests/tls.rs · fn ephemeral_tls_callback_to_exact_event_ack_and_revoke() crates/miru-bridge/src/queue/tests.rs · fn verify_checks_a_single_episode_not_aggregate_series_status()"
  ],
  [
    "Compatibility.html#connect-html5",
    "Evidence lookup",
    "Connect HTML5",
    "Chromium · Local WebM playback, production popup, download and replay into SQLite. Chrome extension APIs were substituted. Limits: No installed extension, real permission prompt, named streaming site, automatic handoff or provider update verified. project/STATUS.md · Chrome extension API boundary substituted extensions/mirusync-connect/tests/browser.py · HTML5 fixture + popup + JSONL + Rust replay"
  ],
  [
    "Compatibility.html#source-data",
    "Evidence lookup",
    "Source data",
    "Machine-readable source: project/COMPATIBILITY.json . Use the readiness guide for the wider acceptance criteria."
  ],
  [
    "SIMKL.html",
    "SIMKL sync",
    "Local status and SIMKL",
    "Watched means MiruSync recorded a local watch. To check an anime episode, review the match before you authorize anything. To check a previous attempt, read the queue before trying again."
  ],
  [
    "SIMKL.html#three-separate-states",
    "SIMKL sync",
    "Three separate states",
    "Where you look What it tells you Local tracking Watched and Watch history refer to this library. Playback, bookmarks and manual edits need no account. SIMKL API Off by default. A pending event is local. An account lookup or watchlist read does not authorize sending history. Live sign-in, delivery and readback are unverified. SIMKL website MiruBrowse opens public pages in supported builds. Signing in through your system browser does not select a bridge account or change its queue. The site and API can have different accounts. Stop if either identity is unexpected. MiruSync Connect records browser video observations, not SIMKL credentials."
  ],
  [
    "SIMKL.html#review-an-anime-episode",
    "SIMKL sync",
    "Review an anime episode",
    "Match one SIMKL anime title ID plus one regular episode number . Check the release year, edition and episode title or air date. On a public address like simkl.com/anime/ID/title/episode-13 , ID identifies the anime entry and 13 is the episode. Neither is your account number, a local row number or the ID of an individual episode. What you see What to do Aerial River - 13 If the chosen entry actually lists this episode as 13, review that pair. The filename alone proves nothing. Aerial River S02E01 Keep it local. A new run may start at 1 under another ID, or continue the prior count. Never add 12 or strip the season to force a match. 13-14 , OVA 1 , SP 1 or no episode Don't split one watch into two, count a special as regular episode 1 or mark the entire series. Two editions both have episode 13 Compare release dates and titles. If the exact entry is still unclear, leave both unlinked. These are invented examples. SIMKL’s anime guide separates native numbering from TVDB season mapping. The episode list uses the parent anime ID. Regular episodes are sequential within that entry; specials use season zero. A number from another catalog isn't a substitute. Check this match before playing ."
  ],
  [
    "SIMKL.html#open-a-public-page",
    "SIMKL sync",
    "Open a public page",
    "MiruBrowse is experimental . In-app browsing needs a network connection and Microsoft Edge WebView2 on Windows. The earlier d1c45fa ZIP has no panel. Local library edits need neither a browser nor a connection. Select a card. Choose SIMKL or press Ctrl+B. Paste a public https://simkl.com/ movie, anime or TV link without query strings, fragments or sign-in codes. Alternatively choose Visit in MiruBrowse under SIMKL home , navigate to the title and choose Use page . Compare the destination with your selection. For anime, use a single sequential episode. Stop if the numbers differ. This panel won’t convert seasons or ranges. An unnumbered anime title can open its title page only. Choose Open in MiruBrowse or Open in system browser . Use Back to library (or Library in a narrow window) to return. Forget link clears the card link. In v0.1.1, Local: Absolute episode means the card has one sequential number, not that the show is correct. Title only accepts just the anime title page. Special , Season numbering , Episode range and Check numbering don't give you a regular episode link. Card links last only until you quit. They don't enable sync. If WebView2 is unavailable, choose the system browser or check the runtime . Keep website sign-in in your system browser."
  ],
  [
    "SIMKL.html#inspect-local-events",
    "SIMKL sync",
    "Inspect local events",
    "In PowerShell beside the extracted tools, use the disposable $db from First run . Close the desktop after marking a test episode watched. These commands inspect your build and local library; they do not contact SIMKL. .\\miru-bridge.exe --help .\\miru-tool.exe list \"$db\" .\\miru-bridge.exe events \"$db\" MEDIA identifies a library item. EVENT identifies an action on that item. A title can have several events. If you can't distinguish two rows, stop rather than choosing the first. Adding a title without playing it or changing its watch state can leave the events list empty. Keep this output private. In PowerShell, use .\\miru-bridge.exe and .\\miru-tool.exe for the shorter commands below when you’re in their folder. From a source checkout , inspect events with: cargo run --locked -p miru-bridge -- events \"$db\""
  ],
  [
    "SIMKL.html#opt-in-to-an-anime-queue",
    "SIMKL sync",
    "Opt in to an anime queue",
    "Windows v0.1.1 · One supervised episode. Check miru-bridge --help first. The v0.1.0 package has the manual bridge only. Live delivery is unverified. For testing, use only an approved test account with explicit write permission. Never send a replay or fictional title. Choose a fresh episode. Add one real, not-yet-watched anime episode before playback. Check its category and number. Use miru-bridge anime-items LIBRARY to find media= beside the right title and episode. Check miru-tool list LIBRARY for zero credit and miru-bridge events LIBRARY for prior watches. Stop if this isn't a fresh first watch. A manual mark, replay import or rewatch doesn’t qualify. Check the catalog. For a separate read-only check, run miru-bridge anime-catalog SIMKL_ID EPISODE PUBLIC_CLIENT_ID in an interactive terminal. Use your registered app’s public client ID. This online lookup checks the parent title and a single aired regular episode. It sends no local filename and doesn't sign in, save a mapping or write history. If you know the TVDB coordinates, miru-bridge anime-catalog-tvdb SIMKL_ID TVDB_SEASON TVDB_EPISODE PUBLIC_CLIENT_ID checks a cross-reference only. It doesn't convert the file. Check the account. miru-bridge account PUBLIC_CLIENT_ID requests read-only access in your system browser. Use its numeric ACCOUNT , not your username. Check the exact episode is unwatched on that same account before the trial. If you can't establish a baseline, stop. See registration and permissions . Choose one player. Stop other trackers, including desktop tracking. Open the intended player with the clip paused at the start. Use miru-tool players to find the exact current PLAYER_ID . If it isn’t listed, stop here . Run this from the folder containing the new tools. Replace LIBRARY with the existing database path and the other capitals with the values above. Never substitute a secret or token for the public client ID. .\\miru-bridge.exe anime-watch \"LIBRARY\" ACCOUNT MEDIA SIMKL_ID EPISODE PUBLIC_CLIENT_ID \"PLAYER_ID\" Before pressing Play: compare the local and SIMKL titles, edition, episode, account and player. Press Enter without typing the confirmation to decline. Only type the displayed WATCH phrase if you want one history write at completion . Approve the same API account in your system browser. Wait for “Watching the confirmed episode” before you play. Keep this terminal open. A seek doesn't earn credit. Ctrl+C stops the listener but cannot undo a write in flight. A qualifying event is staged locally before one delivery attempt. The queued record can survive interruption. A restart never authorizes another send. Check status before any manual recovery. After a crash: confirm the watcher is no longer running. If an abandoned opt-in blocks the library, miru-bridge anime-dismiss LIBRARY ACCOUNT MEDIA clears that one local consent. Use the original media ID, not the event number. It makes no SIMKL request and leaves delivery records unchanged. Check status separately. This command doesn't run at startup, save a token, send on reconnect, or approve the next episode. It doesn't cover movies, TV or rewatches."
  ],
  [
    "SIMKL.html#manual-transfer",
    "SIMKL sync",
    "Manual transfer",
    "For a single event, the bridge guide explains preview , stage , status and cancel . Preview the event against the exact provider title ID. Staging records your decision in the local .simkl.sqlite3 file beside your library. Back up both files . Don't stage the same watch twice. send starts the manual write flow. Confirm the exact account, episode and action before agreeing. Press Enter instead of confirming to leave the event pending. For an incorrect provider ID on an unattempted Pending manual item, review rematch first. A local Mark unwatched does not remove remote history."
  ],
  [
    "SIMKL.html#what-counts-as-success",
    "SIMKL sync",
    "What counts as success",
    "Run miru-bridge status LIBRARY ACCOUNT locally. Find the same event , SIMKL title and attempt count. A missing row isn’t a receipt. A server can acknowledge one episode without echoing its number. Queue state Next step Pending Staged locally. No delivery confirmed. Cancelled Stopped locally. This doesn't delete anything on SIMKL. NeedsAuth Obtain a new grant for the correct account. Deferred Respect the retry deadline. No automatic retry is implied. Rejected Check the match and registration before retrying. Unknown The request may have arrived. Check the exact account and episode. Don't resend blindly. Acknowledged The response passed the bridge's checks. Verify the episode independently. For an interrupted Pending event, review the original ID and action before using the manual send flow . Never restage an uncertain write. Check the exact episode instead."
  ],
  [
    "SIMKL.html#check-the-exact-episode",
    "SIMKL sync",
    "Check the exact episode",
    "For Unknown or Acknowledged history, miru-bridge verify LIBRARY ACCOUNT EVENT SIMKL_ID PUBLIC_CLIENT_ID checks the selected item online without retrying the write. This watched lookup needs another grant with write scope because it uses POST. It does not edit history or change the delivery state. Check the same account, catalog ID and that episode's own watched flag . A series marked completed, an episode count or a neighboring episode doesn't prove this watch. Missing or contradictory details are inconclusive. Even the same UTC second cannot tell you which client recorded it. For a supervised trial , note these results separately: one local completion, one queue event and attempt, response state, then the exact episode's change from unwatched to watched. Check neighboring episodes are unchanged. An already watched episode can't demonstrate a new change. If the response is Unknown , keep that uncertainty even if the remote flag now says watched. Never resend just to test."
  ],
  [
    "SIMKL.html#watching-versus-history",
    "SIMKL sync",
    "Watching versus history",
    "Watching can report a current playhead through /scrobble/start . Starting presence can finish an eligible previous SIMKL session. The scrobble guide describes player actions, not timer or seek updates. Its default 80% stop threshold is not MiruSync's 50% local viewing rule . The manual bridge doesn't send automatic pause or stop calls. Watched uses Add to History for one reviewed item with the watch time. For anime, check for one explicitly numbered episode. Never substitute a whole season, a series completion or a made-up stop percentage. See how the Windows trackers differ ."
  ],
  [
    "SIMKL.html#two-watchlist-previews",
    "SIMKL sync",
    "Two watchlist previews",
    "snapshot-preview reads a synthetic file offline . No login, network request or library import. watchlist-preview reads a private list online after separate, read-only system-browser authorization for the matching numeric API account. It displays a temporary list. It doesn't import items, prove an episode was watched or send changes."
  ],
  [
    "SIMKL.html#account-safety",
    "SIMKL sync",
    "Account safety",
    "Use a registered SIMKL Auth V2 public desktop client with an approved redirect. Follow the system-browser prompt for account operations. Never share tokens, passwords, authorization URLs, callback URLs or an installer containing a personal key. Use only an explicitly approved test account for a live check. Confirm the original state and intended direction first. After a timeout or account switch, inspect the provider before retrying. Protect your library · Troubleshoot a missing update"
  ],
  [
    "Privacy.html",
    "Privacy and data",
    "Keep your library private",
    "A library can reveal what you watch even without a connected account. Use invented titles for tests and keep your actual database out of shared folders, screenshots and bug reports."
  ],
  [
    "Privacy.html#find-the-database",
    "Privacy and data",
    "Find the database",
    "The desktop's explicit --db path is the simplest way to choose a test file. Otherwise check MIRUSYNC_DB , then the default for your OS. The command-line tool takes a database path directly for library commands. Platform Default desktop path Windows %LOCALAPPDATA%\\MiruSync\\library.sqlite3 Linux $XDG_DATA_HOME/MiruSync/library.sqlite3 or ~/.local/share/MiruSync/library.sqlite3 macOS ~/Library/Application Support/MiruSync/library.sqlite3 These are storage locations, not a statement that the desktop or player adapters have been tested on all three systems. Keep the file on a private local volume. Don't assume it has application-level encryption."
  ],
  [
    "Privacy.html#program-files-and-personal-data",
    "Privacy and data",
    "Program files and personal data",
    "On Windows, Setup is designed to put the program in %LOCALAPPDATA%\\Programs\\MiruSync . The data normally lives in %LOCALAPPDATA%\\MiruSync . These are different folders. Two installations can open the same database. A custom --db path, including a test file in a portable folder, may be somewhere else entirely. A MiruBrowse build can also create a separate website profile under %LOCALAPPDATA%\\MiruSync\\MiruBrowse\\SIMKL . That profile is not a library backup or a SIMKL API grant. Keep it out of support attachments. Before removing or changing builds , identify the actual library path and keep a private copy."
  ],
  [
    "Privacy.html#test-a-backup-and-restore",
    "Privacy and data",
    "Test a backup and restore",
    "In PowerShell with the disposable library , choose two unused destinations. These commands are for a build whose miru-tool --help lists backup and restore . $snapshot = Join-Path $work.FullName \"saved.sqlite3\" $restored = Join-Path $work.FullName \"restored.sqlite3\" cargo run --locked -p miru-tool -- backup \"$db\" \"$snapshot\" cargo run --locked -p miru-tool -- restore \"$snapshot\" \"$restored\" cargo run --locked -p miru-tool -- list \"$restored\" Compare a known item with the original. Open the copy using --db \"$restored\" to check bookmarks and favorites without replacing your current library. If a destination or its SQLite journal already exists, pick a completely new path. The snapshot includes the local library and history, not live player sessions, credentials or the provider queue. Keep it private. The snapshot retains the local library ID. Never send provider updates from both the original library and its restored copy."
  ],
  [
    "Privacy.html#keep-a-separate-archive",
    "Privacy and data",
    "Keep a separate archive",
    "Choose Stop tracking if active and quit MiruSync. Use Ctrl+C for any independent command-line listener. Close other processes using that database. Copy the database, its adjacent .simkl.sqlite3 queue if present, and any matching SQLite journal, WAL and SHM files together to a new private folder. Keep the original unchanged. Don't copy just the main file from an active library. Check a second copy with miru-tool list using the copy's path . Keep one untouched backup. Inspect a known title, progress and watched state. Never test a restore by overwriting your only good copy. A queue can tie an account number to a title ID and pending actions. Keep it private. After restoring, inspect the account and delivery states before authorizing any new request. A browser profile, a saved link and a queued watch are not sign-in credentials for the bridge. This is a manual precaution, not a claim of automatic backups or a version migration guarantee. See SQLite's guidance on copying databases ."
  ],
  [
    "Privacy.html#what-never-goes-in-a-report",
    "Privacy and data",
    "What never goes in a report",
    "Exclude authorization links, codes, tokens, cookies, private player IDs, full paths, database files, provider exports and personal watch history. Even a command-line listing can expose titles. Reproduce with a new library and share only the minimum redacted steps. Safe troubleshooting · Provider boundaries"
  ],
  [
    "Troubleshooting.html",
    "Troubleshooting",
    "Find the failing step",
    "Keep your original database intact. Start with one invented title in a disposable copy, and stop at the first step that fails."
  ],
  [
    "Troubleshooting.html#setup",
    "Troubleshooting",
    "Setup",
    "Windows blocks the file or asks for administrator access: Stop. Check the exact package and hash . Don’t bypass a warning. MiruSync Setup is intended for your own Windows account. No desktop shortcut: Search for MiruSync in Start. For a portable ZIP, open the extracted mirusync.exe instead. After an update: Don’t uninstall or delete the data folder to fix a missing library. Check the database path before going back ."
  ],
  [
    "Troubleshooting.html#portable-zip",
    "Troubleshooting",
    "Portable ZIP",
    "No desktop app: If you see another ZIP, use Extract All on it. If you see Cargo.toml , you have the source archive. Look for mirusync.exe rather than opening a command-line helper. A file is missing, unfamiliar or changed: Don’t mix previews, run a partial copy or disable security tools. Check the source revision in BUILD.md against the original download details. Extract a trusted copy to a new folder and check the files again . No Watch history or sample file: An older preview can have the same ZIP name. Check the source revision before assuming a player broke. An empty library after restarting: Double-clicking uses the environment or default path. If you started with --db .\\preview.sqlite , reopen from the same folder with the same command ."
  ],
  [
    "Troubleshooting.html#cannot-start",
    "Troubleshooting",
    "Cannot start",
    "Cargo cannot find a manifest: use the workspace folder containing Cargo.toml , not the site or wiki directory. The static hub isn't the application. Missing compiler, SDK or native libraries: compare your target with the build prerequisites . Keep the lockfile; don't remove it to suppress a version error. The window fails but the tool runs: check whether a real desktop session and compatible graphics stack are available. Use miru-tool list on the same database before assuming data was lost."
  ],
  [
    "Troubleshooting.html#empty-library",
    "Troubleshooting",
    "Empty library",
    "Check --db , MIRUSYNC_DB and the default path . A new path can lead to a different, empty library. If the database is busy, stop the listener and close other instances before retrying. If it is unsupported, preserve the file and check which build created it. Don't force a migration."
  ],
  [
    "Troubleshooting.html#missing-or-wrong-episode",
    "Troubleshooting",
    "Missing or wrong episode",
    "Confirm the clip is playing, not paused on a preview. Use Media players or command-line discovery . If no player is listed, don't guess a process name. A player may not publish a usable system session. Check the player matrix . If the player is listed but the title is wrong, test a uniquely named file. Record the expected year, season and episode using a synthetic example. Do not merge look-alike titles. If the episode changes without the window changing, check a second episode separately. Keep ambiguous matches local."
  ],
  [
    "Troubleshooting.html#wrong-anime-episode",
    "Troubleshooting",
    "Wrong anime episode",
    "Season 2 became episode 1 or 13: stop tracking and compare the release year and episode title on the exact SIMKL entry . Don't relabel TV numbering as anime to force a match. A range or special won't link: keep it local. One observation doesn’t prove two watches. An OVA may have its own entry or be listed as a special. Right number, wrong show: use Forget link in MiruBrowse. This clears a website shortcut only. Check any separate queued event before attempting a correction."
  ],
  [
    "Troubleshooting.html#position-changed-but-watched-did-not",
    "Troubleshooting",
    "Position changed but watched did not",
    "A jump to the end doesn't count the skipped interval. Replay a continuous stretch without seeking. Check the configured percentage, whether timing is available, and whether the current section was already counted. See the 24-minute example ."
  ],
  [
    "Troubleshooting.html#webview2",
    "Troubleshooting",
    "WebView2",
    "No MiruBrowse button? Check the build first. The earlier d1c45fa ZIP doesn’t include this feature. Installing the runtime won’t add it to that build. “WebView2 could not start” affects the embedded site. Try Open in system browser for the selected link or Visit in system browser for SIMKL home. To use the embedded view, check the Microsoft Edge WebView2 Runtime and restart MiruSync. On a managed PC, ask your administrator about a missing runtime. Page blocked or wrong episode? Use a public media link , not a sign-in page or redirect. Confirm the show and episode. Sign-in, downloads and other sites don’t belong in this panel. A failed page load doesn’t mean your local history was lost."
  ],
  [
    "Troubleshooting.html#my-browser-export-is-missing",
    "Troubleshooting",
    "My browser export is missing",
    "The extension keeps the recording in the selected tab until you save it. A file download request is not proof of a completed download. Check the recording and export before navigating away."
  ],
  [
    "Troubleshooting.html#local-only",
    "Troubleshooting",
    "Local only",
    "No anime commands: check miru-bridge --help . The v0.1.0 manual bridge doesn't include the v0.1.1 supervised watch . Signing into the site won't add commands. Watched but not sent: check the library path and the API account. A local watch, a pending delivery and a provider acknowledgement are different states. Timeout or unknown result: look up the exact episode . Don’t switch accounts, delete the queue or retry to see whether the first attempt worked."
  ],
  [
    "Troubleshooting.html#report-a-problem",
    "Troubleshooting",
    "Report a problem",
    "Copy the outline below and replace private names with synthetic ones. Include the first failing step, not your whole log. Version or build / Setup or Portable / Windows version: First failing step and exact error (remove private details): Expected result vs what happened after reopening: If relevant: player or WebView2 version, invented title and duration: What to redact · Start a clean test"
  ],
  [
    "Architecture.html",
    "Architecture",
    "Follow an observation",
    "A media session reports playback. The local library turns credible intervals into viewing progress. A remote account change needs its own evidence."
  ],
  [
    "Architecture.html#a-local-recording",
    "Architecture",
    "A local recording",
    "Select a source. The Windows adapter in miru-detection uses system media sessions. The miru-tool watch command listens to the exact player you chose, not every video on the machine. Receive an observation. The data includes a source, session, title, playback state, time of observation and position. Duration, media type, speed and episode information help interpret the sample. Resolve identity. miru-core interprets the title. A local record is not a provider identity. Don't collapse a remake, an absolute anime episode or a special into another item because the titles look alike. Update local state. MiruCore keeps library data in SQLite across processes. An observed position and distinct played intervals answer different questions. Read the worked example . Inspect the result. The GPUI desktop and miru-tool list can point at the same library. Agreement after reopening is stronger evidence than a changed screen alone."
  ],
  [
    "Architecture.html#selected-file-playback",
    "Architecture",
    "Selected-file playback",
    "On Unix the mpv adapter observes a single child process through a private inherited connection. It uses the file's name for local identification. Dropping a second file into the player is not consent to track that second file. This path is separate from Windows system media sessions."
  ],
  [
    "Architecture.html#the-provider-boundary",
    "Architecture",
    "The provider boundary",
    "miru-bridge is the local-to-provider boundary. In a correct delivery path, an explicitly chosen account and media mapping precede a network request. A saved event must not become a successful delivery merely because it was queued. SIMKL evidence explains how to distinguish the two."
  ],
  [
    "Architecture.html#independent-lifetimes",
    "Architecture",
    "Independent lifetimes",
    "The terminal listener runs until you stop it. Closing a graphical window isn't proof of a resident tray service, automatic startup or background recovery. Those require separate Windows verification. The desktop must not need an always-open website to track playback. Component Role Scope MiruCore Local domain and database Native Rust MiruSync desktop Library and local edits Native Rust + GPUI MiruBridge Provider operations Live verification pending MiruSync Connect One selected HTML video and local export Chromium preview, manual replay MiruBrowse Public SIMKL pages on demand Windows WebView2 runtime unverified MiruCalendar Deduplicated, time-zone-aware releases Planned"
  ],
  [
    "Architecture.html#verify-the-workspace",
    "Architecture",
    "Verify the workspace",
    "Run from a complete checkout with the locked dependencies and required platform libraries: cargo fmt --all -- --check cargo test --locked --workspace A passing unit suite does not verify Windows playback, credentials or browser sessions. Release checks and benchmark protocol cover those separately."
  ],
  [
    "Benchmarks.html",
    "Benchmarks",
    "Measure the whole workload",
    "No performance win is claimed. Use the same workload, account permissions and playback conditions for every tracker. An offline command finishing quickly tells us nothing about the cost of a connected tray app."
  ],
  [
    "Benchmarks.html#a-measured-linux-example",
    "Benchmarks",
    "A measured Linux example",
    "Five headless mpv 0.40.0 runs each played a 16-second synthetic episode. The first Watched event landed at 8.000–8.153 seconds of viewing credit. The final credit was 15.539–15.917 seconds . This conservative shortfall matters: the trials do not show 100% completion. Across the first 13 samples of each run, the median of the five run-level resident memory medians was 73.44 MB . Median time-weighted CPU use was 13.42% of one core . Both figures include the debug test process and mpv , not an idle tracker. The database ran in memory. Reproduce the measurements and inspect the caveats ."
  ],
  [
    "Benchmarks.html#targets",
    "Benchmarks",
    "Targets",
    "These are engineering goals from the project brief , not observed results. Metric Goal Evidence still needed Background memory Under 10 MB where feasible Process tree, private and resident memory Active tracking memory Under 25 MB where feasible Same clip and observation window Detection Under 100 ms Player event to local update Native cold start Under 500 ms where feasible Launch to usable window, not process spawn Idle CPU and disk Near zero Sustained samples plus wakeups Background GPU None GPU counters with window closed Idle network Necessary synchronization only Request counts and bytes, no payloads Browser processes after close None attributable to the closed surface Before, during and after process snapshots Kernel drivers None required Installer and runtime inspection"
  ],
  [
    "Benchmarks.html#fair-comparisons",
    "Benchmarks",
    "Fair comparisons",
    "SIMKL TV Tracker: compare the same TV episode on Windows, not an unsupported movie. SIMKL's product page describes a driver, a personalized installer and a 70% threshold. Use a disposable isolated environment. Never share its installer. ByteTrix : match player settings, media identification, offline queuing and live account permissions. Record exactly which player integrations are enabled. MAL-Sync : use the same browser version and equivalent clean profiles. Include browser workers and content processes. Compare each extension against a separate browser-only control. These are publisher descriptions and evaluation criteria, not measured equivalence. See the comparison baseline ."
  ],
  [
    "Benchmarks.html#compare-anime-tracking",
    "Benchmarks",
    "Compare anime tracking",
    "The three percentages answer different questions. MiruSync defaults to 50% of distinct local viewing time . SIMKL TV Tracker advertises 70% and automatic online reporting for TV and anime, without an offline queue. The separate SIMKL scrobble API defaults to 80% on stop. It isn't the Windows app's specification. In v0.1.1, supervised anime follows one approved first watch in the foreground. It can stage one completion and try one history write. It doesn't follow the next episode or upload on reconnect. The official Windows tracker runs in the tray. Its identification popup isn't proof of a history update. Completion may wait for close or the next file. Capture a local trial first. Keep detection, correct episode, local completion, user approval and remote readback separate. A supervised process that ends at completion can't stand in for a resident tracker through a five-minute capture. A manual TV send isn't automatic TV tracking. No matched Windows comparison is established."
  ],
  [
    "Benchmarks.html#repeatable-trial",
    "Benchmarks",
    "Repeatable trial",
    "For the official Windows tracker, use the paired test instructions only if both products sustain the same workload. Stop if Windows blocks the driver, tracking stops early, or one side is local-only and the other syncs an account. Record not comparable , not a zero. In a source checkout, set up the profiler . Follow the paired instructions for five alternating pairs each at idle and during playback: 20 separate five-minute captures. From the repository root in that PowerShell session, inspect the campaign: python -B scripts/profile/windows_pair.py compare \"$campaign\" --brief Retain incomplete runs. These counters cover selected user processes, not drivers, GPU cost, network, or sync latency. For broader testing outside those uninterrupted captures: Record build identifiers and hashes, Windows image, CPU, RAM, GPU, power mode, player version, media hash and enabled integrations. Keep media and personal data private. Capture cold launch, five minutes idle, five minutes active, pause, a forward seek, replay, genuine threshold crossing and the next episode. Repeat after an offline interval, restart and reconnect. Measure window shutdown and the residual background tree separately. Match thresholds where possible and run a second pass at each product's defaults. Include helpers, services, drivers and the full browser tree. Count unsupported tests separately. Repeat each supported case at least five times, rotate run order, retain raw samples and report the median and spread. Distinguish false matches, missed events, duplicate writes and premature completion from latency. Check that search still returns the first, middle and last items of a large synthetic library and that full-library bulk edits keep all records. Faster numbers don't count if data or behavior disappeared."
  ],
  [
    "Benchmarks.html#evidence-template",
    "Benchmarks",
    "Evidence template",
    "Build / SHA-256 / OS / date: Scenario / account mode / player / fixture hash: Time window / sampling interval / included processes: Measured values and units / source of each measurement: Expected and observed identities / duplicates / missing events: Trials / median / range / interference: Unmeasured, unsupported or failed cases: How evidence affects release readiness"
  ],
  [
    "Readiness.html",
    "Readiness",
    "What is ready?",
    "The Windows v0.1.1 prerelease is available. Choose Setup or Portable , then check your player locally . Live SIMKL delivery is a separate test."
  ],
  [
    "Readiness.html#package-evidence",
    "Readiness",
    "Package evidence",
    "The installer receipt for 0b4dfdb8f2c0670fff0daf42d99c6bc8d8a5a692 records a Windows x64 CI run on OS build 26100. It checked installed files, the Start shortcut and uninstall entry, two native window launches and removal with a separate synthetic library preserved. That run did not test real player timing, interactive library edits, WebView2 navigation, a live account or performance against another tracker. The receipt covers Setup, not a Portable desktop session."
  ],
  [
    "Readiness.html#v012-candidate",
    "Readiness",
    "v0.1.2 candidate",
    "The exact Windows CI run built source 1fdb0000b97a87b8b14f302806f6ae55032ea854 . The candidate artifact requires GitHub sign-in and may expire. It is not a public stable release. Use the v0.1.1 prerelease guide for the current public downloads. Setup upgraded the v0.1.1 preview in place on the Windows x64 runner, reopened the window, and preserved the synthetic library through uninstall. Separate same-source tests exercised two test clips and the native embedded browser with an offline page. They do not verify a Portable desktop session, a user-selected player with a full episode, or live SIMKL sign-in or sync."
  ],
  [
    "Readiness.html#evidence",
    "Readiness",
    "Evidence",
    "The acceptance ledger includes earlier builds. Match each result to its own revision. This index groups the original requirements by question, not by completion percentage. Question Scope What has been compared, and on what hardware? T001–T008, T074–T082, T118–T119 What runs in the background, and how much does it cost? T009–T018 Which players and filenames are understood? T019–T024, T121 Can I connect SIMKL or use an actual provider website? T025–T036, T124 Which desktop controls and playback indicators work? T037–T042, T073 Which other accounts can I use independently? T043–T047, T086–T091, T122 How are privacy, recovery and updates handled? T048–T053, T116–T117 What was built, tested and packaged? T054–T062 Is a watch counted at the right time and only once? T063–T072, T083–T085 Which browsers and streaming sites work end to end? T092–T102, T120, T123 Can I discover releases or manage a large library? T103–T115, T125"
  ],
  [
    "Readiness.html#capture-a-windows-trial",
    "Readiness",
    "Capture a Windows trial",
    "Local only. Use a private Windows test session, a non-private clip with a known episode and one standalone player. Stop other trackers and leave the clip paused at the start. In PowerShell beside the checked programs , run: $trial = New-Item -ItemType Directory -Path (Join-Path $env:LOCALAPPDATA (\"MiruTrial-\" + [guid]::NewGuid())) $db = Join-Path $trial.FullName 'trial.sqlite3' Get-FileHash -Algorithm SHA256 -LiteralPath .\\mirusync.exe, .\\miru-tool.exe, .\\miru-bridge.exe | Select-Object @{Name='File';Expression={Split-Path -Leaf $_.Path}}, Hash | Export-Csv -NoTypeInformation -NoClobber -LiteralPath (Join-Path $trial.FullName 'build.csv') Get-Content .\\BUILD.md .\\miru-tool.exe players Keep this terminal open. If the player is missing or ambiguous, record blocked and stop here . Otherwise, choose its exact ID. This uses a new database with the default 50% threshold. $player = Read-Host 'Exact player ID' if (@(.\\miru-tool.exe players) -ccontains $player) { .\\miru-tool.exe watch \"$db\" \"$player\" } else { throw 'Player not found' } Wait for Tracking only before pressing Play. Play a short stretch at normal speed, pause, jump past halfway and resume briefly. Pause again. Press Ctrl+C in PowerShell and run .\\miru-tool.exe list \"$db\" . The jump must not count as viewed time or complete the episode. Return to the start. Repeat only the player block with the same database. Play continuously past halfway. Stop the player, press Ctrl+C , then inspect the result: .\\miru-tool.exe list \"$db\" .\\miru-bridge.exe events \"$db\" .\\mirusync.exe --db \"$db\" Compare viewed percentage with time actually played, not the last position. Expect one Watched event for the correct episode. Check Watch history (Ctrl+H), quit, and repeat the last line to check persistence. A missing event, early completion or wrong episode is a failed trial. Repeat with a fresh directory for each player and package. Keep privately: build.csv contains only binary names and hashes. Note the package hash, OS and player versions, expected versus observed timing, event count and whether the same result reopened. Don’t post the directory, command output or library. Prepare a redacted report ."
  ],
  [
    "Readiness.html#windows-checks",
    "Readiness",
    "Windows checks",
    "These are tests to run , not passing results. Test Setup and Portable separately, with an isolated library and a non-private clip. Record the source commit, exact filename, SHA-256, OS build and app versions with each result. A CI build or file hash does not demonstrate interactive playback. Path What would count as a pass Setup and removal With a standard Windows user, install without elevation, launch from Start, upgrade and uninstall. Check program files and shortcuts separately from the user library, queue and custom data. Verify that data survives. Test rollback with a separate copy. Portable Extract into a fresh writable folder. Run without Setup. Check the normal and custom database paths, restart from a different folder and confirm which library reopens. Launch and save On a clean Windows desktop, check the package, launch the app, add an invented episode and bookmark it. Reopen the same library. Confirm the bookmark, zero viewing credit and retained local edits. Verify backup and restore into a separate file. Player and history Identify the exact player and episode. Compare play, pause, seek and rewind to actual time viewed. Check one completion per pass, switch episodes, stop, restart and confirm no further capture without opt-in. Repeat with two active players, only one selected. Browser playback Install Connect in a test profile, select one eligible video, save observations and replay into a fresh library. Verify only the chosen title gained valid credit. Test every browser and site separately. SIMKL API On an explicitly approved test account, confirm identity in the system browser. Only with separate write approval, send one reviewed event and verify the exact movie or episode remotely. Test cancellation, expiration, offline retry and uncertain delivery without duplicates. Anime opt-in For v0.1.1 supervised playback , use a fresh episode with a confirmed parent ID, not the local trial database. Verify no write by default, no guessed season, range, special or remake, and no transfer from a replay. Test queue persistence, cancellation, account changes and ambiguous replies. Check before and after . A receipt alone does not establish remote history. SIMKL website In a build that includes MiruBrowse, open a public episode in WebView2. Verify its identity, back/forward/reload, resize, library return and browser teardown without changing watch history. Check the explicit system-browser option with WebView2 missing. Embedded sign-in and session restoration are not certified. Account separation With the website signed out or using a different authorized test account, API identity, queue ownership and pending operations must not change. Website login is not API authorization. Keep each result separate: not run , blocked , failed or passed for this build . Record the first mismatch and redact the report . Only an explicit evidence entry qualifies a particular combination."
  ],
  [
    "Readiness.html#release-gates",
    "Readiness",
    "Release gates",
    "G001 is open. A development checkout, a binary that compiles, a screenshot and a successful fixture are all different from a tested release. Local playback: verify the actual player and UI across pause, seek, restart, two simultaneous players, episode changes and rewatches. Test thresholds at 1%, 25%, 50%, 75%, 90% and 100%. Account delivery: use an authorized account, confirm the exact media identity and remote change, and exercise offline recovery, expiration, conflicts and account isolation. Browser and desktop: verify approved sites, accessibility, session persistence, resource release, tray behavior and uncapped library workflows on the intended operating system. Performance: attach matched workload evidence with misses and regressions, not just successful timings. Distribution: verify the actual Windows package, provenance, checksum, install, restart, rollback and recovery. Check source, published documentation and complete private checkpoint readback separately. Try the independent local check · Inspect support by source"
  ],
  [
    "sources/Scope.html#T001",
    "Requested scope",
    "T001",
    "Initialize development in https://github.com/Herbertofury/MiruSync."
  ],
  [
    "sources/Scope.html#T002",
    "Requested scope",
    "T002",
    "Adopt our latest shared project pillars, AGENTS.md standards, development workflows, and Zero-Loss execution principles."
  ],
  [
    "sources/Scope.html#T003",
    "Requested scope",
    "T003",
    "Thoroughly investigate SIMKL's official Windows tracker, including its architecture, detection mechanisms, supported players, resource consumption, functionality, and limitations."
  ],
  [
    "sources/Scope.html#T004",
    "Requested scope",
    "T004",
    "Investigate ByteTrix's Media Player Scrobbler, MAL-Sync, and all other relevant leading media trackers."
  ],
  [
    "sources/Scope.html#T005",
    "Requested scope",
    "T005",
    "Establish a detailed competitor feature matrix and reproducible performance baselines."
  ],
  [
    "sources/Scope.html#T006",
    "Requested scope",
    "T006",
    "Conduct a comprehensive research pass for the latest and greatest compatible technologies, libraries, repositories, forks, algorithms, and implementations available at execution time."
  ],
  [
    "sources/Scope.html#T007",
    "Requested scope",
    "T007",
    "Adopt, merge, port, or adapt superior compatible existing implementations where appropriate."
  ],
  [
    "sources/Scope.html#T008",
    "Requested scope",
    "T008",
    "Establish actual performance and functionality baselines before claiming superiority."
  ],
  [
    "sources/Scope.html#T009",
    "Requested scope",
    "T009",
    "Build the main application and background engine in native Rust, using GPUI for the graphical interface wherever technically appropriate."
  ],
  [
    "sources/Scope.html#T010",
    "Requested scope",
    "T010",
    "Separate the lightweight always-running tracking engine from the graphical interface and integrated browser."
  ],
  [
    "sources/Scope.html#T011",
    "Requested scope",
    "T011",
    "Use native event-driven operating system integration, playback APIs, and efficient IPC instead of continuous polling wherever possible."
  ],
  [
    "sources/Scope.html#T012",
    "Requested scope",
    "T012",
    "Implement a persistent local database with transactional writes, migrations, recovery, and incremental synchronization."
  ],
  [
    "sources/Scope.html#T013",
    "Requested scope",
    "T013",
    "Implement native system tray integration, single-instance handling, optional Windows startup, and clean shutdown."
  ],
  [
    "sources/Scope.html#T014",
    "Requested scope",
    "T014",
    "Implement shared extensible media-player, website, and provider adapter architectures."
  ],
  [
    "sources/Scope.html#T015",
    "Requested scope",
    "T015",
    "Profile and optimize CPU, RAM, private working set, committed memory, disk activity, GPU usage, network traffic, wakeups, and startup latency."
  ],
  [
    "sources/Scope.html#T016",
    "Requested scope",
    "T016",
    "Implement efficient event subscriptions, incremental processing, single-flight requests, adaptive fallback polling, intelligent caching, and deduplication."
  ],
  [
    "sources/Scope.html#T017",
    "Requested scope",
    "T017",
    "Verify that browser and graphical interface resources are released after closing their respective surfaces."
  ],
  [
    "sources/Scope.html#T018",
    "Requested scope",
    "T018",
    "Benchmark the complete process tree against SIMKL's official tracker and alternative trackers using equivalent workloads."
  ],
  [
    "sources/Scope.html#T019",
    "Requested scope",
    "T019",
    "Implement native Windows media-session detection using GSMTC where supported."
  ],
  [
    "sources/Scope.html#T020",
    "Requested scope",
    "T020",
    "Implement dedicated player adapters, IPC integrations, playback APIs, and efficient fallback detection."
  ],
  [
    "sources/Scope.html#T021",
    "Requested scope",
    "T021",
    "Implement Linux MPRIS and macOS equivalents where available."
  ],
  [
    "sources/Scope.html#T022",
    "Requested scope",
    "T022",
    "Implement browser-based media detection through MiruSync Connect."
  ],
  [
    "sources/Scope.html#T023",
    "Requested scope",
    "T023",
    "Implement media-server integrations using supported APIs, webhooks, and playback events."
  ],
  [
    "sources/Scope.html#T024",
    "Requested scope",
    "T024",
    "Develop intelligent media identification using filenames, titles, release metadata, provider IDs, episode numbers, playback context, and other reliable identification signals."
  ],
  [
    "sources/Scope.html#T063",
    "Requested scope",
    "T063",
    "Immediately detect when an identified episode or movie begins actual playback and mark it as Currently Watching."
  ],
  [
    "sources/Scope.html#T064",
    "Requested scope",
    "T064",
    "Immediately synchronize watching activity with connected tracking services wherever supported, without imposing an arbitrary minimum viewing duration."
  ],
  [
    "sources/Scope.html#T065",
    "Requested scope",
    "T065",
    "Automatically mark the individual movie or episode as Watched immediately when the configured completion threshold is reached."
  ],
  [
    "sources/Scope.html#T066",
    "Requested scope",
    "T066",
    "Set the default completion threshold to 50% of actual viewed media duration."
  ],
  [
    "sources/Scope.html#T067",
    "Requested scope",
    "T067",
    "Provide an adjustable completion threshold between 1% and 100%, with optional separate settings for movies, television, anime, individual players, and websites."
  ],
  [
    "sources/Scope.html#T068",
    "Requested scope",
    "T068",
    "Accurately track unique viewed portions of media, including viewing progress accumulated across multiple sessions."
  ],
  [
    "sources/Scope.html#T069",
    "Requested scope",
    "T069",
    "Prevent seeking, buffering, pausing, trailers, previews, advertisements, and duplicate playback events from incorrectly triggering completion."
  ],
  [
    "sources/Scope.html#T070",
    "Requested scope",
    "T070",
    "Implement configurable handling of rewatches, automatic episode transitions, resumed playback, multiple concurrent players, and playback-speed changes."
  ],
  [
    "sources/Scope.html#T071",
    "Requested scope",
    "T071",
    "Implement immediate local status updates, durable offline synchronization, and automatic reconciliation when connectivity returns."
  ],
  [
    "sources/Scope.html#T072",
    "Requested scope",
    "T072",
    "Provide clear controls for undoing incorrect completion, correcting identification, and manually marking or unmarking media."
  ],
  [
    "sources/Scope.html#T025",
    "Requested scope",
    "T025",
    "Implement real SIMKL authentication using the latest supported official authorization flows."
  ],
  [
    "sources/Scope.html#T026",
    "Requested scope",
    "T026",
    "Implement secure persistent authorization, token renewal or reauthorization, account switching, logout, and reconnect recovery."
  ],
  [
    "sources/Scope.html#T027",
    "Requested scope",
    "T027",
    "Implement complete initial library synchronization and efficient incremental bidirectional synchronization."
  ],
  [
    "sources/Scope.html#T028",
    "Requested scope",
    "T028",
    "Implement durable offline queues, retries, rate-limit awareness, conflict resolution, and duplicate prevention."
  ],
  [
    "sources/Scope.html#T029",
    "Requested scope",
    "T029",
    "Support watched history, playback progress, ratings, watchlists, statuses, supported collections, rewatches, and all other relevant supported account operations."
  ],
  [
    "sources/Scope.html#T030",
    "Requested scope",
    "T030",
    "Implement an intelligent synchronization center displaying pending, completed, failed, conflicting, and retried operations."
  ],
  [
    "sources/Scope.html#T031",
    "Requested scope",
    "T031",
    "Implement a real integrated browser using WebView2 on Windows or the best verified compatible native browser technology."
  ],
  [
    "sources/Scope.html#T032",
    "Requested scope",
    "T032",
    "Load the genuine SIMKL website, not a recreated approximation, screenshot, iframe mockup, or limited wrapper."
  ],
  [
    "sources/Scope.html#T033",
    "Requested scope",
    "T033",
    "Implement persistent authenticated browser sessions, back and forward navigation, refresh, tabs, bookmarks, downloads, context menus, zoom, fullscreen, and session restoration."
  ],
  [
    "sources/Scope.html#T034",
    "Requested scope",
    "T034",
    "Implement contextual navigation between native media cards and their exact provider pages."
  ],
  [
    "sources/Scope.html#T035",
    "Requested scope",
    "T035",
    "Support legitimate login redirects, MFA, account verification, and supported third-party sign-in, with external authentication handoff where required."
  ],
  [
    "sources/Scope.html#T036",
    "Requested scope",
    "T036",
    "Verify browser resource teardown and persistent session restoration."
  ],
  [
    "sources/Scope.html#T037",
    "Requested scope",
    "T037",
    "Create a functional interactive design reference and IIS based on the actual application architecture and visual direction."
  ],
  [
    "sources/Scope.html#T038",
    "Requested scope",
    "T038",
    "Implement a complete native graphical interface with coherent design tokens, excellent typography, beautiful animations, compact layouts, and responsive interactions."
  ],
  [
    "sources/Scope.html#T039",
    "Requested scope",
    "T039",
    "Implement fully functional application surfaces for:"
  ],
  [
    "sources/Scope.html#T040",
    "Requested scope",
    "T040",
    "Implement powerful search, filtering, sorting, contextual actions, bulk editing, keyboard shortcuts, customizable layouts, and persistent preferences."
  ],
  [
    "sources/Scope.html#T041",
    "Requested scope",
    "T041",
    "Implement a live identification and correction interface with meaningful confidence information."
  ],
  [
    "sources/Scope.html#T042",
    "Requested scope",
    "T042",
    "Implement excellent native tray functionality, currently watching information, synchronization status, configurable notifications, and quick actions."
  ],
  [
    "sources/Scope.html#T073",
    "Requested scope",
    "T073",
    "Implement live playback progress, completion threshold indicators, watched status, remaining viewing time until automatic completion, and quick access to tracking preferences."
  ],
  [
    "sources/Scope.html#T043",
    "Requested scope",
    "T043",
    "Implement Trakt integration."
  ],
  [
    "sources/Scope.html#T044",
    "Requested scope",
    "T044",
    "Implement AniList integration."
  ],
  [
    "sources/Scope.html#T045",
    "Requested scope",
    "T045",
    "Implement MyAnimeList integration."
  ],
  [
    "sources/Scope.html#T046",
    "Requested scope",
    "T046",
    "Research and integrate other worthwhile tracking providers using supported capabilities."
  ],
  [
    "sources/Scope.html#T047",
    "Requested scope",
    "T047",
    "Implement cross-provider identity matching, independent account state, configurable synchronization directions, and conflict management."
  ],
  [
    "sources/Scope.html#T086",
    "Requested scope",
    "T086",
    "Implement Kitsu integration."
  ],
  [
    "sources/Scope.html#T087",
    "Requested scope",
    "T087",
    "Investigate and implement Anime-Planet integration wherever supported."
  ],
  [
    "sources/Scope.html#T088",
    "Requested scope",
    "T088",
    "Investigate and implement AniDB integration using its supported access methods."
  ],
  [
    "sources/Scope.html#T089",
    "Requested scope",
    "T089",
    "Investigate and implement Shikimori integration wherever supported."
  ],
  [
    "sources/Scope.html#T090",
    "Requested scope",
    "T090",
    "Discover and integrate additional popular anime and media tracking services."
  ],
  [
    "sources/Scope.html#T091",
    "Requested scope",
    "T091",
    "Implement a comprehensive connected-provider management interface."
  ],
  [
    "sources/Scope.html#T092",
    "Requested scope",
    "T092",
    "Conduct a comprehensive current research pass across popular anime streaming websites, tracking extensions, MAL-Sync's supported website adapters, and available playback integration methods."
  ],
  [
    "sources/Scope.html#T093",
    "Requested scope",
    "T093",
    "Create a comprehensive supported-website registry with documented capabilities and compatibility evidence."
  ],
  [
    "sources/Scope.html#T094",
    "Requested scope",
    "T094",
    "Implement MiruSync Connect for Opera GX and other Chromium-based browsers."
  ],
  [
    "sources/Scope.html#T095",
    "Requested scope",
    "T095",
    "Implement Firefox compatibility."
  ],
  [
    "sources/Scope.html#T096",
    "Requested scope",
    "T096",
    "Implement efficient browser-to-Rust communication through supported native messaging or a securely authenticated local IPC mechanism."
  ],
  [
    "sources/Scope.html#T097",
    "Requested scope",
    "T097",
    "Implement reliable website-specific media identification and episode detection."
  ],
  [
    "sources/Scope.html#T098",
    "Requested scope",
    "T098",
    "Implement browser playback monitoring, pause and resume detection, actual viewing coverage, automatic episode transitions, and adjustable completion thresholds."
  ],
  [
    "sources/Scope.html#T099",
    "Requested scope",
    "T099",
    "Implement automatic synchronization to all selected connected tracking providers."
  ],
  [
    "sources/Scope.html#T100",
    "Requested scope",
    "T100",
    "Implement an extensible website adapter framework with regression fixtures and compatibility tests."
  ],
  [
    "sources/Scope.html#T101",
    "Requested scope",
    "T101",
    "Implement user-customizable website inclusion, exclusion, tracking preferences, and per-site completion thresholds."
  ],
  [
    "sources/Scope.html#T102",
    "Requested scope",
    "T102",
    "Support tracking playback inside MiruBrowse as well as supported external browsers."
  ],
  [
    "sources/Scope.html#T103",
    "Requested scope",
    "T103",
    "Implement a comprehensive anime, television, and movie release calendar."
  ],
  [
    "sources/Scope.html#T104",
    "Requested scope",
    "T104",
    "Synchronize upcoming releases from supported tracking providers and reliable metadata sources."
  ],
  [
    "sources/Scope.html#T105",
    "Requested scope",
    "T105",
    "Implement personalized release tracking based on currently watching media and watchlists."
  ],
  [
    "sources/Scope.html#T106",
    "Requested scope",
    "T106",
    "Implement seasonal anime browsing and discovery."
  ],
  [
    "sources/Scope.html#T107",
    "Requested scope",
    "T107",
    "Implement configurable upcoming-episode and release notifications."
  ],
  [
    "sources/Scope.html#T108",
    "Requested scope",
    "T108",
    "Implement time-zone-aware release dates, calendar filtering, and calendar export."
  ],
  [
    "sources/Scope.html#T109",
    "Requested scope",
    "T109",
    "Implement deduplicated cross-provider release records."
  ],
  [
    "sources/Scope.html#T110",
    "Requested scope",
    "T110",
    "Implement a unified native library combining connected provider data."
  ],
  [
    "sources/Scope.html#T111",
    "Requested scope",
    "T111",
    "Implement intelligent duplicate detection and canonical media identity resolution."
  ],
  [
    "sources/Scope.html#T112",
    "Requested scope",
    "T112",
    "Implement configurable synchronization rules, account-specific library views, and combined views."
  ],
  [
    "sources/Scope.html#T113",
    "Requested scope",
    "T113",
    "Implement bulk status editing, rating changes, collection management, and watched-history corrections."
  ],
  [
    "sources/Scope.html#T114",
    "Requested scope",
    "T114",
    "Implement library import and export, including supported provider-specific formats."
  ],
  [
    "sources/Scope.html#T115",
    "Requested scope",
    "T115",
    "Implement detailed media pages with episode lists, progress, artwork, metadata, provider links, release information, and synchronization status."
  ],
  [
    "sources/Scope.html#T048",
    "Requested scope",
    "T048",
    "Implement secure credential storage using appropriate operating system facilities."
  ],
  [
    "sources/Scope.html#T049",
    "Requested scope",
    "T049",
    "Implement local-first data ownership, privacy controls, backup, restoration, import, export, and data migration."
  ],
  [
    "sources/Scope.html#T050",
    "Requested scope",
    "T050",
    "Implement detailed but lightweight diagnostics, structured logs, health checks, and actionable error messages."
  ],
  [
    "sources/Scope.html#T051",
    "Requested scope",
    "T051",
    "Implement safe automatic recovery after crashes, interrupted synchronization, connectivity loss, and player restarts."
  ],
  [
    "sources/Scope.html#T052",
    "Requested scope",
    "T052",
    "Implement an efficient, user-controlled update mechanism with verified release provenance and rollback support."
  ],
  [
    "sources/Scope.html#T053",
    "Requested scope",
    "T053",
    "Provide a native installer, portable builds where practical, complete documentation, and simple onboarding."
  ],
  [
    "sources/Scope.html#T116",
    "Requested scope",
    "T116",
    "Implement privacy controls for individual websites, players, media titles, accounts, notifications, and tracking sessions."
  ],
  [
    "sources/Scope.html#T117",
    "Requested scope",
    "T117",
    "Implement meaningful synchronization history, undo capabilities, and recovery for erroneous updates."
  ],
  [
    "sources/Scope.html#T074",
    "Requested scope",
    "T074",
    "Compare actual idle and active CPU consumption."
  ],
  [
    "sources/Scope.html#T075",
    "Requested scope",
    "T075",
    "Compare actual idle and active RAM consumption across the complete process tree."
  ],
  [
    "sources/Scope.html#T076",
    "Requested scope",
    "T076",
    "Compare playback detection latency and identification accuracy."
  ],
  [
    "sources/Scope.html#T077",
    "Requested scope",
    "T077",
    "Compare synchronization latency and reliability."
  ],
  [
    "sources/Scope.html#T078",
    "Requested scope",
    "T078",
    "Compare supported players, media formats, and streaming platforms."
  ],
  [
    "sources/Scope.html#T079",
    "Requested scope",
    "T079",
    "Compare startup times, background wakeups, disk activity, GPU usage, and network traffic."
  ],
  [
    "sources/Scope.html#T080",
    "Requested scope",
    "T080",
    "Compare recovery after internet outages, authorization expiration, application crashes, and player restarts."
  ],
  [
    "sources/Scope.html#T081",
    "Requested scope",
    "T081",
    "Compare automatic completion behavior, configuration options, quality of life, and account management functionality."
  ],
  [
    "sources/Scope.html#T082",
    "Requested scope",
    "T082",
    "Produce a reproducible side-by-side comparison report with actual measurements and supporting evidence."
  ],
  [
    "sources/Scope.html#T118",
    "Requested scope",
    "T118",
    "Compare MiruSync with ByteTrix's Media Player Scrobbler under equivalent workloads."
  ],
  [
    "sources/Scope.html#T119",
    "Requested scope",
    "T119",
    "Compare MiruSync Connect against MAL-Sync for supported website coverage, detection accuracy, resource consumption, and tracking behavior."
  ],
  [
    "sources/Scope.html#T054",
    "Requested scope",
    "T054",
    "Establish the canonical repository, actual environment, toolchain, build commands, and test infrastructure."
  ],
  [
    "sources/Scope.html#T055",
    "Requested scope",
    "T055",
    "Implement and runtime-test one complete vertical slice from playback detection through media identification, immediate watching status, automatic completion, account synchronization, and native UI."
  ],
  [
    "sources/Scope.html#T056",
    "Requested scope",
    "T056",
    "Extend the proven architecture across every required player, provider, website, interface, and workflow."
  ],
  [
    "sources/Scope.html#T057",
    "Requested scope",
    "T057",
    "Test real playback sessions, pauses, seeks, rewatches, identification failures, duplicate events, offline queues, authorization expiry, application restarts, and synchronization conflicts."
  ],
  [
    "sources/Scope.html#T058",
    "Requested scope",
    "T058",
    "Test real SIMKL website navigation, authentication, persistent sessions, native synchronization, and browser resource teardown."
  ],
  [
    "sources/Scope.html#T059",
    "Requested scope",
    "T059",
    "Benchmark idle tracking, active tracking, large libraries, startup, shutdown, GUI responsiveness, and integrated browser usage."
  ],
  [
    "sources/Scope.html#T060",
    "Requested scope",
    "T060",
    "Perform comprehensive regression testing, runtime verification, accessibility checks, and security review."
  ],
  [
    "sources/Scope.html#T061",
    "Requested scope",
    "T061",
    "Produce verified release builds, installers, checksums, documentation, and performance comparison reports."
  ],
  [
    "sources/Scope.html#T062",
    "Requested scope",
    "T062",
    "Synchronize complete source changes to the canonical GitHub repository, maintain its live Wiki, and upload complete project artifacts and checkpoint exports to Google Drive."
  ],
  [
    "sources/Scope.html#T083",
    "Requested scope",
    "T083",
    "Verify automatic completion at multiple thresholds, including 1%, 25%, 50%, 75%, 90%, and 100%."
  ],
  [
    "sources/Scope.html#T084",
    "Requested scope",
    "T084",
    "Verify that watching status is immediate, completion is triggered exactly once per qualifying viewing session, and progress survives restarts and resumed playback."
  ],
  [
    "sources/Scope.html#T085",
    "Requested scope",
    "T085",
    "Verify that automatic episode transitions, simultaneous players, seeking, playback-speed changes, and offline synchronization cannot corrupt watching history."
  ],
  [
    "sources/Scope.html#T120",
    "Requested scope",
    "T120",
    "Runtime-test supported anime streaming website adapters and automatic multi-provider synchronization."
  ],
  [
    "sources/Scope.html#T121",
    "Requested scope",
    "T121",
    "Verify cross-provider identity resolution, anime numbering differences, specials, alternate titles, remakes, and ambiguous matches."
  ],
  [
    "sources/Scope.html#T122",
    "Requested scope",
    "T122",
    "Verify account isolation, configurable synchronization directions, and preservation of independent provider preferences."
  ],
  [
    "sources/Scope.html#T123",
    "Requested scope",
    "T123",
    "Verify that MiruSync Connect does not introduce unnecessary background browser CPU or RAM usage."
  ],
  [
    "sources/Scope.html#T124",
    "Requested scope",
    "T124",
    "Verify persistent integrated-browser sessions across restarts and resource release when the browser closes."
  ],
  [
    "sources/Scope.html#T125",
    "Requested scope",
    "T125",
    "Verify complete large-library browsing, searching, filtering, sorting, and bulk operations without artificial content caps."
  ],
  [
    "sources/Scope.html#G001",
    "Requested scope",
    "G001",
    "MiruSync operates as a complete, premium-quality native desktop media tracking and synchronization application, with every required supported integration implemented and runtime-verified."
  ]
];

window.miruGuide = [
  [
    "index.html",
    "Field guide",
    "MiruSync field guide",
    "Welcome to the MiruSync wiki! Track what you actually watched. A jump to the credits moves your bookmark, not your watch history. Development preview. Start with a disposable local library. No provider login is needed for the walkthrough. A Windows release and live account sync still need independent verification."
  ],
  [
    "index.html#pick-a-starting-point",
    "Field guide",
    "Pick a starting point",
    "Try a local library · Add a title, reopen it and check the saved state. Understand the 50% rule · See what pauses, rewinds and seeks count toward an episode. Check a player or service · Find out where a live test is still needed. Diagnose a missing update · Separate detection, playback, storage and account problems."
  ],
  [
    "index.html#trust-and-privacy",
    "Field guide",
    "Trust and privacy",
    "A local Watched label tells you about one movie or episode. It does not confirm a remote update or complete an entire series. How SIMKL differs · Protect your library"
  ],
  [
    "index.html#under-the-hood",
    "Field guide",
    "Under the hood",
    "Follow an observation from a player to the local database. See how benchmarks work and what still blocks a release . MiruSync · Watch Anywhere. Sync Everywhere. · Source repository"
  ],
  [
    "Getting-Started.html",
    "Getting started",
    "Try a local library",
    "Start without an account or a media player. Put your first title in a separate database so you can check that it survives a restart."
  ],
  [
    "Getting-Started.html#before-you-start",
    "Getting started",
    "Before you start",
    "Use the complete development checkout, not just the Wiki or a copy of the project hub. Open a terminal in the folder containing Cargo.toml , Cargo.lock and rust-toolchain.toml . This is a source build. You'll need Rust with rustup , a native build toolchain and network access for dependencies on the first build. On Windows use the MSVC C++ build tools and Windows SDK. The graphical app also needs a working desktop session."
  ],
  [
    "Getting-Started.html#windows-quick-start",
    "Getting started",
    "Windows quick start",
    "In PowerShell , create a unique test folder and add one invented title. Keep this terminal open for the following commands. $work = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString())) $db = Join-Path $work.FullName \"library.sqlite3\" cargo run --locked -p miru-tool -- add \"$db\" \"Aerial River S01E03\" cargo run --locked -p miru-tool -- list \"$db\" Look for your title with no viewing credit. Adding a title shouldn't mark it watched. Keep the value of $db if you want to return to this test later."
  ],
  [
    "Getting-Started.html#open-the-native-app",
    "Getting started",
    "Open the native app",
    "Use the same database to inspect the title. The listing runs after the desktop closes. cargo run --locked -p miru-desktop -- --db \"$db\" cargo run --locked -p miru-tool -- list \"$db\" Try these checks before you close the window: Press Ctrl+F , search for Aerial River and select the result. Make sure the season and episode are correct before you move on. Choose the pencil beside Playback position . Enter 7:05 and save it. You should see the new bookmark without gaining seven minutes of viewing credit. Select the star, open Favorites , and check that the same title appears. Mark watched changes the local flag. Mark unwatched reverses it without deleting provider history. Use Ctrl+N to add a second title such as Harbor Light (2025) . To fix a match, choose Correct identification and keep the intended year or episode in the revised name. Use Ctrl+R to refresh. Close the app with Ctrl+Q . After the listing command completes, reopen it with the same --db path and check the star and bookmark. If the window won't open, try the command-line example alone. It doesn't require a graphical session. Find the failing step ."
  ],
  [
    "Getting-Started.html#check-playback-on-windows",
    "Getting started",
    "Check playback on Windows",
    "This is an experimental player test, not a guarantee that a particular player exposes usable data. Start a non-private test clip. List the sessions, copy one exact player ID, and keep the listener running only during the test. cargo run --locked -p miru-tool -- players $player = Read-Host \"Exact player ID\" cargo run --locked -p miru-tool -- watch \"$db\" \"$player\" Press Ctrl+C in the tracker terminal to stop the listener. Closing the desktop alone does not stop it. Run the earlier list command to check the title, position and viewed percentage. An ID alone doesn't prove that the player reports timing or even the correct episode. Check support ."
  ],
  [
    "Getting-Started.html#reproduce-the-offline-check",
    "Getting started",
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
    "For the disposable Windows library in Getting started , try 75%: cargo run --locked -p miru-tool -- threshold \"$db\" 75 For that same 24-minute episode, the target would be 18 distinct minutes . The global setting accepts whole percentages from 1 to 100. Use 50 to restore the default. Don't assume that changing this value rewrites an earlier decision or changes a provider's own threshold."
  ],
  [
    "Coverage.html#what-to-verify",
    "Viewing credit",
    "What to verify",
    "A real player test should cover repeated intervals, a large forward seek, a pause, a restart, a switch to another episode and two players. A fixture replay checks the local rule; it can't verify how a specific player reports progress. Player evidence · Local status versus SIMKL"
  ],
  [
    "Support-Matrix.html",
    "Compatibility",
    "Check compatibility",
    "Windows 11 is the target. The local library and command-line replay are distinct from automatic detection, a provider write or a browser extension. A row here is not an installation recommendation."
  ],
  [
    "Support-Matrix.html#players",
    "Compatibility",
    "Players",
    "Experimental means an adapter exists but this exact combination still needs live playback evidence. Planned means don't rely on it in this preview. Source Current boundary Windows system media sessions (GSMTC) Experimental. Select one exact session source with the Windows walkthrough . VLC, PotPlayer, MPC-HC, MPC-BE, other Media Player Classic variants, mpv No per-player runtime certification. Test whether the player publishes a session, an identifiable title, position and duration. Windows Media Player and Windows Media Player Legacy Separate targets. Neither app's session proves support for the other. Kodi, Plex, Jellyfin, Emby, Stremio Dedicated playback or server adapters are planned. A local player reporting a title isn't a server integration. Local and network files A player can expose metadata. No requirement to scan folders, mount shares or import your media for the offline test. Linux MPRIS and macOS media sessions Not certified here. A working library on an OS doesn't imply working detection. Check title, episode, paused status, seek handling and timing against what you see. If any field is wrong, isolate the failure before attempting provider sync."
  ],
  [
    "Support-Matrix.html#tracking-services",
    "Compatibility",
    "Tracking services",
    "Account Native account updates In-app website SIMKL Manual, one-event CLI bridge. Live account delivery unverified. Planned Trakt, AniList, MyAnimeList Planned per provider Planned Kitsu, Anime-Planet, AniDB, Shikimori Capability review and integration pending Planned A service supporting a feature on its website does not prove an API supports it. Treat watch history, ratings, lists, favorites, notes, rewatch counts and account preferences as separate capabilities. No bulk account edits or history imports are part of this walkthrough."
  ],
  [
    "Support-Matrix.html#streaming-sites",
    "Compatibility",
    "Streaming sites",
    "MiruSync Connect is planned. A title in a system media session is not a verified site adapter. None of the following has a verified Connect-to-provider workflow in this preview. Site Site-specific tracking Account sync from site Crunchyroll Planned Not verified HIDIVE Planned Not verified Netflix Planned Not verified Hulu Planned Not verified Amazon Prime Video Planned Not verified Disney+ Planned Not verified Max Planned Not verified YouTube Planned Not verified Apple TV+ Planned Not verified Opera GX, other Chromium browsers and Firefox require separate extension and permission tests. Use only playback you can access normally. A provider website, an external browser extension and MiruBrowse are different integrations."
  ],
  [
    "Support-Matrix.html#how-to-qualify-a-row",
    "Compatibility",
    "How to qualify a row",
    "Record the operating system, exact player/site and browser versions, adapter version, build, synthetic or consented test title and date. Test start, pause, seek, next episode, restart and exit. For a provider, add a redacted readback of the same account and media ID. See release gates · Troubleshoot playback"
  ],
  [
    "SIMKL.html",
    "SIMKL sync",
    "Local status and SIMKL",
    "Seeing Watched in MiruSync isn't a receipt from SIMKL. The offline walkthrough never signs in or changes your account. The command-line bridge handles one explicitly selected event at a time. Live authorization and delivery still need account verification."
  ],
  [
    "SIMKL.html#inspect-local-events",
    "SIMKL sync",
    "Inspect local events",
    "Use the separate test database from Getting started . Mark one test title watched in the native app, close it, then run: cargo run --locked -p miru-bridge -- events \"$db\" Look for the event number, action and intended episode. The listing can reveal private titles. An empty list is normal if you only added a title without starting playback or changing its watched state. For real items, the bridge guide covers previewing the proposed request, staging one confirmed ID, reviewing the queue by account and cancelling a pending item. These steps do not send the event. Never send synthetic test events to a live account. The interactive account and send commands are separate online actions."
  ],
  [
    "SIMKL.html#what-counts-as-success",
    "SIMKL sync",
    "What counts as success",
    "State Meaning Pending Staged locally. No delivery confirmed. Cancelled The pending event was cancelled locally. NeedsAuth Obtain a new grant for the correct account. Deferred Respect the retry deadline. No automatic retry is implied. Rejected Check the matching details and registration before retrying. Unknown The request may have arrived. Check the exact title and account before doing anything else. Acknowledged The provider response passed the bridge's checks. For a live test, verify the change independently on the same account and episode. These are queue states, not desktop controls. A missing queue record doesn't mean success."
  ],
  [
    "SIMKL.html#watching-versus-history",
    "SIMKL sync",
    "Watching versus history",
    "SIMKL's scrobble guide describes reporting playback actions, not constant progress ticks. A now-watching signal is separate from a durable history addition . A local completion threshold does not change remote API rules. Starting presence can cause SIMKL to close an earlier session. The bridge does not automatically send pause or stop events. For a series, confirm the episode and its numbering. Season 2, episode 1 might be episode 13 in another catalogue. A matching title alone cannot tell you whether it's a remake, special or different season. Do not send a whole-series change as a shortcut."
  ],
  [
    "SIMKL.html#account-safety",
    "SIMKL sync",
    "Account safety",
    "A live check requires the correct public client registration, an approved redirect and an explicitly authorized account. SIMKL Auth V2 describes the browser authorization flow with PKCE. Do not paste a token, password, callback URL or installer containing a personal key into a support report. Use one disposable item on an authorized test account. Confirm the item ID, direction and original state first. After a timeout or account switch, inspect existing history before retrying. A local correction isn't permission to delete remote history. Protect your library · Understand provider failures"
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
    "Privacy.html#make-a-safe-copy",
    "Privacy and data",
    "Make a safe copy",
    "Stop the player listener with Ctrl+C , close the desktop and stop any other process using that database. Copy the database, its adjacent .simkl.sqlite3 queue if present, and any matching SQLite journal, WAL and SHM files together to a new private folder. Keep the original unchanged. Don't copy just the main file from an active library. Check the copy with miru-tool list using the copy's path . Inspect a known title, progress and watched state. Never test a restore by overwriting your only good copy. This is a manual precaution, not a claim of automatic backups or a version migration guarantee. See SQLite's guidance on copying databases ."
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
    "Confirm the clip is playing, not paused on a preview. Run player discovery . If no player is listed, don't guess a process name. A player may not publish a usable system session. Check the player matrix . If the player is listed but the title is wrong, test a uniquely named file. Record the expected year, season and episode using a synthetic example. Do not merge look-alike titles. If the episode changes without the window changing, check a second episode separately. Keep ambiguous matches local."
  ],
  [
    "Troubleshooting.html#position-changed-but-watched-did-not",
    "Troubleshooting",
    "Position changed but watched did not",
    "A jump to the end doesn't count the skipped interval. Replay a continuous stretch without seeking. Check the configured percentage, whether timing is available, and whether the current section was already counted. See the 24-minute example ."
  ],
  [
    "Troubleshooting.html#local-only",
    "Troubleshooting",
    "Local only",
    "The local walkthrough doesn't transmit anything. Check the SIMKL boundary before expecting an account change. For an ambiguous remote result, verify the account and episode on the provider before retrying. Do not reconnect a different account or delete history to clear a queue."
  ],
  [
    "Troubleshooting.html#report-a-problem",
    "Troubleshooting",
    "Report a problem",
    "Copy the outline below and replace private names with synthetic ones. Include the first failing step, not your whole log. Build / OS / player version: Test input (invented title + duration): Actions (including pause, seek, episode switch): Expected vs actual state after reopening: Where it failed: detection / identity / local save / account What to redact · Start a clean test"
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
    "Select a source. The Windows adapter in miru-detection uses system media sessions. The miru-tool watch command listens to the exact player you chose, not every video on the machine. Receive an observation. The data includes a source, session, title, playback state, time of observation and position. Duration, media type, speed and episode information help interpret the sample. Resolve identity. miru-core interprets the title. A local record is not a provider identity. Don't collapse a remake, an absolute anime episode or a special into another item because the titles look alike. Update local state. SQLite keeps library data across processes. An observed position and distinct played intervals answer different questions. Read the worked example . Inspect the result. The GPUI desktop and miru-tool list can point at the same library. Agreement after reopening is stronger evidence than a changed screen alone."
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
    "The terminal listener runs until you stop it. Closing a graphical window isn't proof of a resident tray service, automatic startup or background recovery. Those require separate Windows verification. The desktop must not need an always-open website to track playback. Component Role Scope MiruCore Local domain and database Native Rust MiruSync desktop Library and local edits Native Rust + GPUI MiruBridge Provider operations Live verification pending MiruSync Connect Observe approved browser sites Planned MiruBrowse Genuine provider websites on demand Planned MiruCalendar Deduplicated, time-zone-aware releases Planned"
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
    "Benchmarks.html#repeatable-trial",
    "Benchmarks",
    "Repeatable trial",
    "Record build identifiers and hashes, Windows image, CPU, RAM, GPU, power mode, player version, media hash and enabled integrations. Keep media and personal data private. Capture cold launch, five minutes idle, five minutes active, pause, a forward seek, replay, genuine threshold crossing and the next episode. Repeat after an offline interval, restart and reconnect. Measure window shutdown and the residual background tree separately. Match thresholds where possible and run a second pass at each product's defaults. Include helpers, services, drivers and the full browser tree. Count unsupported tests separately. Repeat each supported case at least five times, rotate run order, retain raw samples and report the median and spread. Distinguish false matches, missed events, duplicate writes and premature completion from latency. Check that search still returns the first, middle and last items of a large synthetic library and that full-library bulk edits keep all records. Faster numbers don't count if data or behavior disappeared."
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
    "This is a development preview . A working local test is useful on its own. It doesn't certify Windows playback, a remote account change or a public release."
  ],
  [
    "Readiness.html#evidence",
    "Readiness",
    "Evidence",
    "The acceptance ledger is the authority for the current build. The original scope keeps every requirement. This index groups those IDs by question, not by completion percentage. Question Scope What has been compared, and on what hardware? T001–T008, T074–T082, T118–T119 What runs in the background, and how much does it cost? T009–T018 Which players and filenames are understood? T019–T024, T121 Can I connect SIMKL or use an actual provider website? T025–T036, T124 Which desktop controls and playback indicators work? T037–T042, T073 Which other accounts can I use independently? T043–T047, T086–T091, T122 How are privacy, recovery and updates handled? T048–T053, T116–T117 What was built, tested and packaged? T054–T062 Is a watch counted at the right time and only once? T063–T072, T083–T085 Which browsers and streaming sites work end to end? T092–T102, T120, T123 Can I discover releases or manage a large library? T103–T115, T125"
  ],
  [
    "Readiness.html#release-gates",
    "Readiness",
    "Release gates",
    "G001 is open. A development checkout, a binary that compiles, a screenshot and a successful fixture are all different from a tested release. Local playback: verify the actual player and UI across pause, seek, restart, two simultaneous players, episode changes and rewatches. Test thresholds at 1%, 25%, 50%, 75%, 90% and 100%. Account delivery: use an authorized account, confirm the exact media identity and remote change, and exercise offline recovery, expiration, conflicts and account isolation. Browser and desktop: verify approved sites, accessibility, session persistence, resource release, tray behavior and uncapped library workflows on the intended operating system. Performance: attach matched workload evidence with misses and regressions, not just successful timings. Distribution: verify the actual Windows package, provenance, checksum, install, restart, rollback and recovery. Check source, published documentation and complete private checkpoint readback separately. Try the independent local check · Inspect support by source"
  ]
];

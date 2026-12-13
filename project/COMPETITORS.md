# MiruSync comparison baseline

Source review, 2026-12-13. The capability claims below come from the publishers; performance and runtime parity have **not** been measured. No third-party installer, extension, account or driver was used for this review.

| Reference | Published approach | What MiruSync needs to measure against it |
| --- | --- | --- |
| [Official SIMKL TV Tracker](https://simkl.com/apps/windows/) | Windows tray app; SIMKL describes a personalized installer, driver-assisted local video detection, television/anime coverage, and completion at 70%. It says updates are paused over driver certificate requirements. | The same supported local TV episode, whole process tree and driver footprint where observable, false matches, live timing, restarts and offline recovery. Test only in an isolated Windows VM. |
| [ByteTrix Media Player Scrobbler](https://github.com/ByteTrix/Media-Player-Scrobbler-for-Simkl) | GPL-3.0 cross-platform source; project documents playback adapters, current position, filename matching, offline queuing and reverse resume on specific players. Its macOS quick start is marked untested. | Equivalent player+title pairs: identity resolution, seek/pause/rewatch correctness, offline convergence, startup and idle/active cost. A Linux result cannot replace Windows comparison. |
| [MAL-Sync](https://github.com/MALSync/MALSync) | GPL-3.0 browser extension and userscript; source documents several tracker providers and page-specific tracking. | Same browser build, sites for which testers have authorized access, playback scenario and browser/profile configuration. Attribute worker/content-script cost to the full browser process tree. |
| [Jellyfin Trakt plugin](https://github.com/jellyfin/jellyfin-plugin-trakt), [Scrob](https://github.com/ellite/scrob) and [SIMKL Jellyfin plugin](https://github.com/lguerard/simkl_jellyfin) | Useful distinct baselines for server-side playback/scrobble events. Scrob documents multi-source webhooks; the SIMKL plugin documents SIMKL playback status integration. | Treat server events as a separate benchmark from native-player tracking. Verify plugin/server versions, isolate test accounts and compute synchronization timing from playback event to confirmed receipt. |

No competitor code was imported for this baseline. GPL implementations are evidence for behavior and tests, not automatically approved dependencies. Provider documentation or a marketing list is not evidence that a specific OS, player build or browser profile works.

## Minimum benchmark receipt

1. Record the OS image, versions, media-fixture hashes, source/library settings, player path and all background components. Use an isolated test profile; do not attach customer or personal watch history.
2. Capture matched idle and active runs with the same input and duration. Record startup to usable UI, event-to-local update, queue-to-provider acknowledgement (if authorized), RSS/private working set, CPU per process, GPU activity, disk I/O, network requests and wakeups. Report medians and spread with raw measurements.
3. Run a short episode and a movie with pause, seek past the completion point without viewing it, actual play through the threshold, duplicate events, app restart and provider offline/reconnect. Count correct, incorrect, undetected and duplicated outcomes separately.
4. Keep different support scopes visible. An idle local app cannot be compared with a fully connected competitor during active playback. An unrun or unsupported case stays unmeasured, never zero.

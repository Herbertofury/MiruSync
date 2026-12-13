# Native playback observation · T019

Use `players()` only when the user requests discovery. It returns the current
Windows media app IDs without media titles. Pass selected IDs, exactly as shown,
to `Policy::selected`; the default policy is off. Ignored IDs always win. The
all-players policy explicitly opts into browser sessions too, which can include
private tabs. Do not enable it silently.

Keep `watch(policy, callback)?` alive for as long as tracking is wanted. Enqueue
the result of each callback for the engine rather than doing UI work there.
Dropping the watcher on the owning thread joins the worker; drain the queue
afterwards for final stop events. An inactive, paused or ignored player is not
evidence that the user watched anything.

## Boundaries

* [Microsoft GSMTC](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager)
  only sees apps that publish sessions. Packaged apps may need
  `globalMediaControl`. The manager requires Windows 10 1809 or later.
* Subscribe to session-list, metadata, state and timeline changes for all
  **selected** sessions, including concurrent sessions from the same app.
  No per-process scans and no player transport commands. While playing, check
  the actual timeline at least every five seconds when the service is responsive.
  A frozen timeline is not extrapolated. Missing/slow metadata, an app that never
  publishes position, and rapid coalesced changes can leave coverage incomplete.
* Source IDs with paths or query strings are excluded. No artwork, URL or
  artist collection. Title screening for trailers/ads is heuristic, not a
  cross-site ad detector or provider match. The engine resolves identity and
  enforces unique-coverage thresholds.
* Run `cargo test -p miru-detection` for the local fixtures. Cross-compilation
  is not evidence of Windows playback. On a Windows test machine, use a
  synthetic clip in an opted-in SMTC player, verify pause/seek/episode switch
  and final stop in the local library, then repeat with a second unselected
  player to confirm it does not enter history.

# MiruSync v0.1.1 · Anime sync early release

MiruSync now treats a SIMKL anime episode as a native episode, not as a guessed
TV season coordinate. It can look up one numbered episode using its public
catalog ID, and watch one explicitly reviewed episode in a selected Windows
player while the interactive bridge is running. The existing local-only library
and one-event manual queue still work without opting into supervised sync.

## What's improved

- More common anime filenames are recognized locally. Ambiguous cour numbering,
  embedded ranges and specials do not automatically become a remote watch.
- The Windows player adapter keeps same-title episode transitions separate.
- SIMKL watchlist preview accepts the native anime object without treating
  aggregated watch counts as exact episode history.
- The read-only public catalog check sends a numeric ID and number only, not
  your filenames or a bearer token. The operator still verifies the exact cour.
- A reviewed Windows watch can stage an eligible first completion before one
  write attempt. Timeout or ambiguous response means stopped for review, not a
  guessed success or repeated write. An acceptance receipt is not independent
  episode history verification.
- The Hub includes an offline example for ambiguous numbering, and the Wiki has
  first-use and help routes. The installer is per-user; Portable is an unsigned
  ZIP. Back up your library privately before upgrading either build.

## How to try it

Use `miru-bridge anime-catalog SIMKL_ID EPISODE PUBLIC_CLIENT_ID` to review
one public regular episode. In an interactive terminal on Windows, use
`miru-bridge anime-watch LIBRARY ACCOUNT MEDIA SIMKL_ID EPISODE PUBLIC_CLIENT_ID PLAYER_ID`
with one fresh local anime entry and its exact currently visible player ID.
Compare both episode identities before confirming and approving SIMKL's
temporary API access.

There is no launch-on-start daemon, account token file, bulk repair or
automatic rewatch sync. Tested fixtures and real provider acceptance are
different: this early release is not evidence of live account sync, all
Windows players working, or lower CPU/memory than SIMKL TV Tracker.

Use the matching release asset and verify its SHA-256 against `SHA256SUMS`.
Never share a private library, account token, authorization URL, or raw
watchlist output. See [the source guide](https://github.com/Herbertofury/MiruSync/blob/v0.1.1/crates/miru-bridge/README.md).

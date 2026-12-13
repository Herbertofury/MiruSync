# Compatibility by target

Check one player, website or account at a time. A Linux test does not certify Windows.

Evidence snapshot: **2026-12-13** · [Verification ledger](../project/STATUS.md) · [Quick compatibility guide](Support-Matrix.md)

- **designed** · In scope. Not verified in use.
- **fixture-tested** · Partly tested with simulated or local inputs.
- **verified-target** · Tested with the real target, only as described.

## Players and media sources

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| VLC | Windows 11 playback with the named player | designed |
| PotPlayer | Windows 11 playback with the named player | designed |
| MPC-HC | Windows 11 playback with the named player | designed |
| MPC-BE | Windows 11 playback with the named player | designed |
| MPV | Windows 11 playback with the named player | designed |
| MPV | Linux x86-64, mpv 0.40.0, one synthetic 16 s clip, headless, default 50% | [verified-target](Compatibility.md#linux-mpv) |
| Kodi | Native player or server playback events | designed |
| Plex | Native player or server playback events | designed |
| Jellyfin | Native player or server playback events | designed |
| Emby | Native player or server playback events | designed |
| Stremio | Native player or server playback events | designed |
| Windows Media Player | Windows 11 playback with the named player | designed |
| Windows Media Player Legacy | Windows 11 playback with the named player | designed |
| Media Player Classic variants | Windows 11 playback with the named player | designed |
| Local media files | Windows 11 file playback and identity | designed |
| Network-hosted media | A selected remote file played locally | designed |
| Browser-based playback | Automatic browser playback tracking | designed |

**Next check:** Verify the exact player build, file or server source, episode identity, pause, seek, restart, multiple players, threshold boundaries and final stop. A Windows app name alone proves none of these.

Scope: T019, T020, T023, T024, T057, T083, T084, T085.

## System media sessions

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| GSMTC | Windows 11 system-session adapter, synthetic observations and target build | [fixture-tested](Compatibility.md#windows-sessions) |
| MPRIS | Linux system-wide session service | designed |
| macOS media sessions | macOS system playback events | designed |

**Next check:** Verify selected and unselected sources simultaneously on the named OS. Check real timing, player changes and observer shutdown.

Scope: T019, T021, T057.

## Tracking accounts

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| SIMKL | One reviewed event and a single-item history check | [fixture-tested](Compatibility.md#simkl-bridge) |
| MyAnimeList | Native account operations | designed |
| AniList | Native account operations | designed |
| Kitsu | Native account operations | designed |
| Anime-Planet | Native account operations | designed |
| AniDB | Native account operations | designed |
| Shikimori | Native account operations | designed |
| Trakt | Native account operations | designed |

**Next check:** With explicit consent, check the correct account, episode identity, grant expiration, disconnection, retries and separate provider readback. Test each operation separately.

Scope: T025, T026, T027, T028, T029, T030, T043, T044, T045, T046, T047, T086, T087, T088, T089, T090, T091, T122.

## Provider websites

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| SIMKL | In-app navigation and session restoration | designed |
| MyAnimeList | In-app navigation and session restoration | designed |
| AniList | In-app navigation and session restoration | designed |
| Kitsu | In-app navigation and session restoration | designed |
| Anime-Planet | In-app navigation and session restoration | designed |
| AniDB | In-app navigation and session restoration | designed |
| Shikimori | In-app navigation and session restoration | designed |
| Trakt | In-app navigation and session restoration | designed |

**Next check:** Exercise the real website on the target browser engine. Verify redirect behavior, persistent sessions, navigation and teardown. A native API response is not website evidence.

Scope: T031, T032, T033, T034, T035, T036, T058, T124.

## Browser integration

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| Chromium | One selected HTML video, local JSONL export and Rust replay | [fixture-tested](Compatibility.md#connect-html5) |
| Opera GX | Installed extension and real permission grants | designed |
| Firefox | Installed extension and real permission grants | designed |

**Next check:** Load the exact signed or unpacked extension build in the named browser. Verify permission prompts, selected-tab isolation, navigation and shutdown. Test native messaging separately from file replay.

Scope: T022, T094, T095, T096, T098, T102, T123.

## Streaming websites

| Target | Tested scope or goal | Status |
| --- | --- | --- |
| Crunchyroll | Site-specific episode recognition and delivery | designed |
| HIDIVE | Site-specific episode recognition and delivery | designed |
| Netflix | Site-specific episode recognition and delivery | designed |
| Hulu | Site-specific episode recognition and delivery | designed |
| Amazon Prime Video | Site-specific episode recognition and delivery | designed |
| Disney+ | Site-specific episode recognition and delivery | designed |
| Max | Site-specific episode recognition and delivery | designed |
| YouTube | Site-specific episode recognition and delivery | designed |
| Apple TV+ | Site-specific episode recognition and delivery | designed |

**Next check:** Use a permitted session on the named site. Check title and episode identity, ad exclusion, pause, seek, autoplay and selected-account readback. Repeat after layout changes.

Scope: T092, T093, T097, T098, T099, T100, T101, T102, T120.

## Linux mpv

**MPV** · All five headless runs produced Watching and Watched for the intended episode. First watched credit was 8.000 to 8.153 seconds.

**Limits:** Synthetic input, debug test and in-memory SQLite only. Final credit was short of 100%. No Windows, interactive desktop, website or provider result.

- `crates/miru-detection/src/mpv.rs` · `fn real_mpv_to_sqlite()`
- `scripts/profile/README.md` · `Five consecutive runs`

[Review the five measured runs](../scripts/profile/README.md).

## Windows sessions

**GSMTC** · The adapter compiled for Windows, and local fixtures exercised the conversion of timeline and player events.

**Limits:** No real Windows media-session runtime result or implied per-player qualification.

- `project/STATUS.md` · `Windows session detection`
- `crates/miru-detection/src/session.rs` · `fn parallel_slots_and_track_changes_get_distinct_sessions()`
- `crates/miru-detection/src/lib.rs` · `fn disabled_or_fully_ignored_never_touches_the_backend()`

## SIMKL bridge

**SIMKL** · Local fixtures exercised account-bound staging, callback and isolated TLS, response checks and single-episode verification.

**Limits:** No personal authorization, live write, remote library convergence or full account management verified.

- `project/STATUS.md` · `SIMKL`
- `crates/miru-bridge/src/auth/tests/tls.rs` · `fn ephemeral_tls_callback_to_exact_event_ack_and_revoke()`
- `crates/miru-bridge/src/queue/tests.rs` · `fn verify_checks_a_single_episode_not_aggregate_series_status()`

## Connect HTML5

**Chromium** · Local WebM playback, production popup, download and replay into SQLite. Chrome extension APIs were substituted.

**Limits:** No installed extension, real permission prompt, named streaming site, automatic handoff or provider update verified.

- `project/STATUS.md` · `Chrome extension API boundary substituted`
- `extensions/mirusync-connect/tests/browser.py` · `HTML5 fixture + popup + JSONL + Rust replay`

## Source data

Machine-readable source: `project/COMPATIBILITY.json`. Use the [readiness guide](Readiness.md) for the wider acceptance criteria.

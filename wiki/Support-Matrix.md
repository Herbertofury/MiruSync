# Check compatibility

**Windows 11 x64 is the primary target.** These instructions do not qualify Windows 10, ARM64 or 32-bit builds. The local library and command-line replay are distinct from automatic detection, a provider write or a browser extension. A row here is not an installation recommendation.

[Look up a specific player, site or account](Compatibility.md) to see exactly what was tested and what still needs proof.

## Players

**Experimental** means an adapter exists but this exact combination still needs live playback evidence. **Planned** means don't rely on it in this preview.

| Source | Current boundary |
| --- | --- |
| Windows system media sessions (GSMTC) | Experimental. Select the exact app with [Media players](Windows-Preview.md#try-a-player) or use the [command line](Getting-Started.md#check-playback-on-windows). |
| VLC, PotPlayer, MPC-HC, MPC-BE, other Media Player Classic variants | No per-player runtime certification. Test whether the player publishes a session, an identifiable title, position and duration. |
| mpv on Linux | [One selected file](Getting-Started.md#try-one-local-file-on-linux). Headless playback on mpv 0.40.0 reached the default threshold in five synthetic tests. No background discovery or Windows mpv certification. |
| Windows Media Player and Windows Media Player Legacy | Separate targets. Neither app's session proves support for the other. |
| Kodi, Plex, Jellyfin, Emby, Stremio | Dedicated playback or server adapters are planned. A local player reporting a title isn't a server integration. |
| Local and network files | A player can expose metadata. No requirement to scan folders, mount shares or import your media for the offline test. |
| Linux MPRIS and macOS media sessions | Not certified here. A working library on an OS doesn't imply working detection. |

Check title, episode, paused status, seek handling and timing against what you see. If any field is wrong, [isolate the failure](Troubleshooting.md#missing-or-wrong-episode) before attempting provider sync.

## Tracking services

| Account | Native account updates | In-app website |
| --- | --- | --- |
| [SIMKL](SIMKL.md) | v0.1.0: manual bridge. [One-episode opt-in](SIMKL.md#opt-in-to-an-anime-queue) is review source only. Live reads and writes are unverified. | [Public pages](SIMKL.md#open-a-public-page) in MiruBrowse builds only. Windows WebView2 runtime behavior unverified. No embedded sign-in. |
| Trakt, AniList, MyAnimeList | Planned per provider | Planned |
| Kitsu, Anime-Planet, AniDB, Shikimori | Capability review and integration pending | Planned |

A service supporting a feature on its website does not prove an API supports it. Treat watch history, ratings, lists, favorites, notes, rewatch counts and account preferences as separate capabilities. No bulk account edits or history imports are part of this walkthrough.

## Streaming sites

[MiruSync Connect](Connect.md) offers a **generic, manually selected HTML video** export for offline replay. It has no site-specific episode identification or automatic account sync. A title in a system media session is not a verified site adapter. None of the following has a verified Connect-to-provider workflow in this preview.

| Site | Site-specific tracking | Account sync from site |
| --- | --- | --- |
| Crunchyroll | Planned | Not verified |
| HIDIVE | Planned | Not verified |
| Netflix | Planned | Not verified |
| Hulu | Planned | Not verified |
| Amazon Prime Video | Planned | Not verified |
| Disney+ | Planned | Not verified |
| Max | Planned | Not verified |
| YouTube | Planned | Not verified |
| Apple TV+ | Planned | Not verified |

Opera GX, other Chromium browsers and Firefox require separate extension and permission tests. Use only playback you can access normally. A provider website, an external browser extension and MiruBrowse are different integrations.

## How to qualify a row

Record the operating system, exact player/site and browser versions, adapter version, build, synthetic or consented test title and date. Test start, pause, seek, next episode, restart and exit. For a provider, add a redacted readback of the **same** account and media ID.

[Windows checks](Readiness.md#windows-checks) · [See release gates](Readiness.md#release-gates) · [Troubleshoot playback](Troubleshooting.md)

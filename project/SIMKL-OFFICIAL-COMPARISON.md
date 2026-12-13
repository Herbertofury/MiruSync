# MiruSync vs. SIMKL TV Tracker for Windows

**December 13, 2026 · Source and package review, not a speed test.** SIMKL
advertises automatic TV and anime reporting. MiruSync can keep local history
without an account. Its v0.1.1 prerelease can also supervise one explicitly
approved anime episode, but does not offer unattended library sync. Neither
product was run against a live account for this comparison.

## Which builds?

- **SIMKL TV Tracker** is the native Windows tray app in [SIMKL's product
  directory](https://simkl.com/apps/windows/), not the community-built
  [ByteTrix scrobbler](https://github.com/ByteTrix/Media-Player-Scrobbler-for-Simkl),
  [browser extensions](https://simkl.com/apps/chrome/) or website. The
  [official download and setup page](https://simkl.com/apps/windows/simkl-tv-tracker/)
  describes a personal installer containing an account key. No further sign-in
  prompt does **not** mean anonymous use. Never publish that installer or URL.
  The [setup guide](https://docs.simkl.org/how-to-use-simkl/advanced-usage/platform-integration/linking-simkl-with-popular-media-centers/media-player-trackers/windows-tv-tracker)
  calls it beta and lists Windows 7/8/10; the directory also lists 11. Updates
  are paused over driver certificate requirements. The exact version, file
  hashes, signature validity and Windows 11 runtime remain unverified.
- **MiruSync**: [Windows v0.1.1 prerelease](https://github.com/Herbertofury/MiruSync/releases/tag/v0.1.1),
  [Windows x64 CI run 49142125882](https://github.com/Herbertofury/MiruSync/actions/runs/49142125882),
  commit `0b4dfdb8f2c0670fff0daf42d99c6bc8d8a5a692`. The unsigned
  installer and portable package match the tested CI artifacts. The
  [installer receipt](https://github.com/Herbertofury/MiruSync/releases/download/v0.1.1/windows-install-evidence.json)
  covers installed files, native window launch/reopen and uninstall preserving
  synthetic library data. It does not establish playback or provider account sync.

## What happens when an episode plays?

| Question | SIMKL's published behavior | MiruSync v0.1.1 prerelease |
| --- | --- | --- |
| What detects it? | A driver observes buffered local file reads. The tray app sends file information to SIMKL. VLC and MPC-HC are listed; movies and PotPlayer are excluded. | [Opt-in Windows media sessions](../crates/miru-detection/README.md) require the selected player to expose useful metadata and timing. [Windows player compatibility](COMPATIBILITY.json) is not yet proven. |
| What counts as watched? | The stated threshold is 70%. The setup page warns completion can wait for close or the next file. The guide also mentions early-close submissions. | [Local coverage](../crates/miru-core/README.md) counts distinct played intervals, not the furthest seek. Default 50%, configurable 1–100%. |
| What reaches the account? | Automatic reporting requires connectivity. SIMKL lists no offline queue for this product. Its **7–15 seconds** estimate concerns the identification popup, not a confirmed history update. | Local history and staged events survive offline. [MiruBridge](../crates/miru-bridge/README.md) requires a registered desktop client, consent and the expected numeric API account. Watchlist preview is read-only. One reviewed event can still be sent manually. The supervised `anime-watch` path accepts only the selected player and one explicitly mapped, approved native SIMKL episode on its first play. It can stage/deliver that watch in the foreground, but is not tray-wide sync or automatic catch-up. Ambiguous deliveries are not blindly retried. No inherited website login. |

## Reproducible Windows comparison

For an **account-free preflight only**, start the test episode, then run these
in PowerShell beside the extracted tools. Use a fresh test directory and no
second tracker. If the player isn't listed, record a detection gap and stop.

```powershell
.\miru-tool.exe players
.\miru-tool.exe threshold .\trial.sqlite 70
.\miru-tool.exe watch .\trial.sqlite '<replace with exact listed player ID>'
# Once the trial ends, stop tracking with Ctrl+C before inspecting local results.
.\miru-tool.exe list .\trial.sqlite
```

For a **matched comparison**:

1. Use isolated copies of the same Windows 11 image with protections intact.
   With approval, provision dedicated test accounts with equivalent history.
   Privately record hashes, versions and signer results for each binary and
   verify the [driver and catalog](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/verifying-the-release-signature).
   If installation is blocked, report that rather than weakening Windows policy.
2. Start with a player-only baseline. Test one tracker at a time with the same
   player build and hashed, authorized local anime episode of known identity.
   Compare the supervised episode envelope on MiruSync, not a fictional
   unattended mode. Record the extra setup actions for each product.
   Count missing sessions and wrong matches. Run defaults, then match at 70%
   using a fresh database without overrides. Test pause, seek, early close,
   uninterrupted viewing, next file, restart and reconnect. Record detection,
   correct identity, local completion, user approval and server confirmation
   separately, including missed and duplicate events.
3. Alternate order over at least five matched idle and active trials. Use
   [the Windows paired sampling protocol](../scripts/profile/Windows-Pair.md) for the player, tracker
   and helpers. Add system tracing for driver cost, disk, GPU, network and
   wakeups. Report medians, ranges and missing observations, not zeros.
   Never rank a local-only path against a connected workflow.

**[T018 and T074–T082](BRIEF.md) remain open.** No comparative CPU, memory,
latency, accuracy or reliability result is established.

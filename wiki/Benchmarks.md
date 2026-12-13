# Measure the whole workload

**No performance win is claimed.** Use the same workload, account permissions and playback conditions for every tracker. An offline command finishing quickly tells us nothing about the cost of a connected tray app.

## A measured Linux example

Five headless mpv 0.40.0 runs each played a 16-second synthetic episode. The first Watched event landed at **8.000–8.153 seconds** of viewing credit. The final credit was **15.539–15.917 seconds**. This conservative shortfall matters: the trials do not show 100% completion.

Across the first 13 samples of each run, the median of the five run-level resident memory medians was **73.44 MB**. Median time-weighted CPU use was **13.42% of one core**. Both figures include the debug test process **and mpv**, not an idle tracker. The database ran in memory. [Reproduce the measurements and inspect the caveats](../scripts/profile/README.md).

## Targets

These are engineering goals from the [project brief](../project/BRIEF.md), not observed results.

| Metric | Goal | Evidence still needed |
| --- | --- | --- |
| Background memory | Under 10 MB where feasible | Process tree, private and resident memory |
| Active tracking memory | Under 25 MB where feasible | Same clip and observation window |
| Detection | Under 100 ms | Player event to local update |
| Native cold start | Under 500 ms where feasible | Launch to usable window, not process spawn |
| Idle CPU and disk | Near zero | Sustained samples plus wakeups |
| Background GPU | None | GPU counters with window closed |
| Idle network | Necessary synchronization only | Request counts and bytes, no payloads |
| Browser processes after close | None attributable to the closed surface | Before, during and after process snapshots |
| Kernel drivers | None required | Installer and runtime inspection |

## Fair comparisons

- **SIMKL TV Tracker:** compare the same TV episode on Windows, not an unsupported movie. [SIMKL's product page](https://simkl.com/apps/windows/) describes a driver, a personalized installer and a 70% threshold. Use a disposable isolated environment. Never share its installer.
- **[ByteTrix](https://github.com/ByteTrix/Media-Player-Scrobbler-for-Simkl):** match player settings, media identification, offline queuing and live account permissions. Record exactly which player integrations are enabled.
- **[MAL-Sync](https://github.com/MALSync/MALSync):** use the same browser version and equivalent clean profiles. Include browser workers and content processes. Compare each extension against a separate browser-only control.

These are publisher descriptions and evaluation criteria, not measured equivalence. See [the comparison baseline](../project/COMPETITORS.md).

## Compare anime tracking

The three percentages answer different questions. MiruSync defaults to **50%** of [distinct local viewing time](Coverage.md#a-24-minute-episode). [SIMKL TV Tracker](https://simkl.com/apps/windows/) advertises **70%** and automatic online reporting for TV and anime, without an offline queue. The separate [SIMKL scrobble API](https://api.simkl.org/guides/scrobble) defaults to **80%** on stop. It isn't the Windows app's specification.

In v0.1.1, [supervised anime](SIMKL.md#opt-in-to-an-anime-queue) follows one approved first watch in the foreground. It can stage one completion and try one history write. It doesn't follow the next episode or upload on reconnect. The [official Windows tracker](https://simkl.com/apps/windows/simkl-tv-tracker/) runs in the tray. Its identification popup isn't proof of a history update. Completion may wait for close or the next file.

[Capture a local trial](Readiness.md#capture-a-windows-trial) first. Keep detection, correct episode, local completion, user approval and [remote readback](SIMKL.md#check-the-exact-episode) separate. A supervised process that ends at completion can't stand in for a resident tracker through a five-minute capture. A manual TV send isn't automatic TV tracking. **No matched Windows comparison is established.**

## Repeatable trial

For the official Windows tracker, use the [paired test instructions](../scripts/profile/Windows-Pair.md) only if both products sustain the same workload. Stop if Windows blocks the driver, tracking stops early, or one side is local-only and the other syncs an account. Record **not comparable**, not a zero.

In a source checkout, [set up the profiler](../scripts/profile/README.md). Follow the paired instructions for five alternating pairs each at idle and during playback: 20 separate five-minute captures. From the repository root in that PowerShell session, inspect the campaign:

```powershell
python -B scripts/profile/windows_pair.py compare "$campaign" --brief
```

Retain incomplete runs. These counters cover selected user processes, not drivers, GPU cost, network, or sync latency.

**For broader testing outside those uninterrupted captures:**

1. Record build identifiers and hashes, Windows image, CPU, RAM, GPU, power mode, player version, media hash and enabled integrations. Keep media and personal data private.
2. Capture cold launch, five minutes idle, five minutes active, pause, a forward seek, replay, genuine threshold crossing and the next episode. Repeat after an offline interval, restart and reconnect. Measure window shutdown and the residual background tree separately.
3. Match thresholds where possible and run a second pass at each product's defaults. Include helpers, services, drivers and the full browser tree. Count unsupported tests separately.
4. Repeat each supported case at least five times, rotate run order, retain raw samples and report the median **and** spread. Distinguish false matches, missed events, duplicate writes and premature completion from latency.
5. Check that search still returns the first, middle and last items of a large synthetic library and that full-library bulk edits keep all records. Faster numbers don't count if data or behavior disappeared.

## Evidence template

```text
Build / SHA-256 / OS / date:
Scenario / account mode / player / fixture hash:
Time window / sampling interval / included processes:
Measured values and units / source of each measurement:
Expected and observed identities / duplicates / missing events:
Trials / median / range / interference:
Unmeasured, unsupported or failed cases:
```

[How evidence affects release readiness](Readiness.md#evidence)

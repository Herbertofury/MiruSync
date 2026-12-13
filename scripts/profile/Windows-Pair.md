# MiruSync vs official SIMKL TV Tracker on Windows

**This is a measurement tool, not a benchmark result.** It observes explicitly
selected processes. It does not launch apps, install anything, select accounts,
communicate with a provider or control a player. The parser can run on Linux;
capture requires Windows. [Install the pinned profiler dependency](README.md#set-up).

## Check comparability before capture

Use the **official** [SIMKL TV Tracker](https://simkl.com/apps/windows/),
not the community Media Player Scrobbler. The publisher describes a Windows
tray app, personalized installer, driver-based detection, TV/anime tracking
and a 70% completion threshold. A movie, a nonmatching synthetic title, or a
headless Linux test is not a supported head-to-head case.

1. Use an isolated, authorized Windows test image. Never copy a personalized
   installer, sign into personal profiles, change driver protections or include
   credentials or watch history. If the official product is unavailable or its
   driver cannot run on the image, record **not measured**.
2. Before timing, verify **both** products recognize the same permitted local
   TV episode in the same player build. Match 70%, the effective tracking
   surface, network state and provider functions. Use `local-only` only if both
   actually work without account sync. Use `test-provider` only if separately
   authorized test identities and equivalent working provider paths are already
   available. A queued item is not an acknowledgment. Otherwise **stop**:
   separate single-workload receipts are appropriate, a comparison is not.
3. Prepare one fixed, private text plan for the whole campaign. List Windows
   image/build, CPU/GPU/RAM, power mode, player/settings, library size, tracker
   versions and file digests, account mode (no identifiers), network conditions,
   enabled integrations, warm-up, expected outcome, observed interface used for
   completion, pre-roll, and included helpers/services. Match functional state,
   not just window size. If minimizing or closing a window stops observation,
   that state is not equivalent to a working tray tracker. Keep the same image,
   disable unrelated work, restore clean test state for every run and warm the
   same inputs in the same order. Do not run both trackers together.
4. Pick the executing tracker root (not an installer or a launcher that exits)
   and the actual player root in Task Manager **Details**. Supply both even if
   the player is a child. Include every detached user-mode helper or dedicated
   service as a separate `--helper-pid`. Never select the sampler, a shell
   hosting it, a shared system host or an unrelated process. If ownership or
   access is uncertain, do not attest scope. Each root's live descendants are
   included recursively, with overlapping instances counted once. Receipts list
   anonymous root aliases in tracker, player, helper order. Recheck IDs after
   every restart. Treat unpublished drivers, shared services, and activity
   between snapshots as limitations, not zero cost.

## Run five alternating pairs for each scenario

Five trials × two trackers × two scenarios = **20 separate five-minute
captures**. For each trial number run idle and active separately. Within each
scenario run MiruSync then SIMKL on odd trials; reverse on even trials. Do
not overlap captures. Keep all receipts, including failures. Use one new
private directory per campaign and put only the raw JSON receipts there.

- **Idle:** leave the same player open with no playback, tracker enabled,
  same settled UI state, no false detection or watch-state changes.
- **Active:** begin clean playback from the start of the same identified
  episode at 1×. Pre-play continuously to the planned capture position without
  seeking. Place the entire five-minute window inside playback, spanning 70%.
  For example, for a 20-minute episode start measuring at 12:00 and finish
  around 17:00; 70% occurs at 14:00. Use the **same** start across trials.
  Record player position at capture start/end and when one matching completion
  first appears. Do not infer viewing from the playhead. Check the observed
  identity and status externally, without opening extra windows that affect
  only one arm. A miss, wrong title, early completion, duplicate, inaccessible
  result or interrupted run is not a pass.

Run from a separate PowerShell terminal at the repository root. Hash only
approved test inputs **before** warming up; use the executing binaries, not
ZIPs or personalized installers. These are operator-declared labels, not a
check of what the selected PIDs actually loaded.

```powershell
# Once per campaign
$campaign = Join-Path $env:TEMP ("MiruSync-pairs-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $campaign | Out-Null
$planHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Private plan file")).Hash
$playerHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Player executable")).Hash
$clipHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Test episode")).Hash

# Before each run, update product, trial, scenario, verified mode and IDs
$product = "mirusync" # or simkl-tv
$trial = 1
$scenario = "idle" # or active
$mode = "local-only" # only if confirmed for both, otherwise see step 2
$buildHash = (Get-FileHash -Algorithm SHA256 -LiteralPath (Read-Host "Tracker executable")).Hash
$trackerPid = Read-Host "Tracker root PID"
$playerPid = Read-Host "Player root PID"
$helperPids = @() # include each detached helper PID here
$file = Join-Path $campaign "$trial-$scenario-$product.json"
$runArgs = @("scripts/profile/windows_pair.py", "capture",
    "--product", $product, "--trial", $trial, "--scenario", $scenario, "--mode", $mode,
    "--tracker-pid", $trackerPid, "--player-pid", $playerPid, "--build-sha256", $buildHash,
    "--plan-sha256", $planHash, "--player-sha256", $playerHash, "--episode-sha256", $clipHash,
    "--out", $file)
foreach ($helperPid in $helperPids) { $runArgs += @("--helper-pid", $helperPid) }
# Invoke only when the measurement window starts
python -B @runArgs
```

At the prompts type `verified` only for confirmed scope and settings.
Enter `idle-clean` or `one-correct-at-70` only when observed, or use the
appropriate failure category. For a successful active trial enter four
whole milliseconds: duration, start, end, first completion. A 20-minute
episode example is `1200000 720000 1020000 840000`. These observations are
**manual**, not proof of provider delivery or interval accounting. Retain
supporting test evidence privately. Missing inputs stay unverified.

## Compare, or explain why no comparison is valid

```powershell
python -B scripts/profile/windows_pair.py compare "$campaign" --brief
# Omit --brief for JSON with all paired values and build/workload identifiers.
```

Capture returns 0 for an eligible individual receipt, 1 for a preserved
failed run, 2 for invalid inputs or capture errors. Comparison returns 2 and
no ranking if a campaign fails validation. Do not prune inconvenient runs.
Fix the cause, retain the failed campaign and start a new, complete one.

The report recomputes counter deltas from raw process frames. It rejects
tree churn, inaccessible roots, invalid CPU/RSS, missing pairs, changed
settings or builds, overlapping clocks and mismatched observation windows.
Each trial needs 301 frames at nominal 1 s, 0.9–1.5 s between observations,
collection ≤0.5 s, elapsed 300 ±15 s, paired durations within 2%, active
start positions within 2 s, and 1× displacement within 3 s of elapsed time.
These tolerances reject obvious drift; they cannot prove uninterrupted play.

Read idle and active independently. CPU is total sampled process CPU delta
divided by measured time, as a percentage of one core. Memory values are
run-level medians in bytes. I/O and context-switch values are rates per
second. Per-product and paired **MiruSync minus SIMKL** values show min,
median and max over runs. A negative delta means less of that *one metric*
in the sampled user-mode workload, not a product win. Missing optional
counters stay null. Summed working sets can double-count shared pages;
private commit is not private working set. Process I/O is not disk-only.
No driver, GPU, network, wakeup, latency or whole-machine result is implied.

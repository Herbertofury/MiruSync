# Process-tree sampling

An optional **maintainer tool**, not a service or a dependency of MiruSync. It samples one explicitly selected test workload plus observable descendants and writes a new local JSON receipt. Use a dedicated test machine or isolated user session. Never attach to unrelated personal processes.

For a direct **MiruSync vs official SIMKL TV Tracker** comparison, use the
[matched Windows protocol](Windows-Pair.md). The single-workload sampler
below cannot establish a head-to-head result on its own.

## Set up

Use Python 3.10+ in a separate development environment with [psutil](https://psutil.io/api/) 7.2.2. Run these commands from the repository root:

```sh
python -m pip install psutil==7.2.2
python -B -m unittest discover -s scripts/profile -v
```

## Capture a trial

Start a synthetic workload and identify its root PID. For a second, detached component use another `--pid`. Do not select a parent shell containing the sampler. Include the same components in both products, for example the player as well as the tracker. Use a new private directory for each run.

```powershell
$tracker = Read-Host "Test tracker PID"
$player = Read-Host "Test player PID"
$receipt = Join-Path $env:TEMP ("MiruSync-" + [guid]::NewGuid() + ".json")
python scripts/profile/tree.py --pid $tracker --pid $player --scenario active --samples 301 --interval 1 --out "$receipt"
```

On Unix, the equivalent in a separate shell is:

```sh
results=$(mktemp -d)
python3 scripts/profile/tree.py --pid "$tracker" --pid "$player" --scenario active --samples 301 --interval 1 --out "$results/active.json"
```

Set `tracker` and `player` to the actual test PIDs first. Repeat with `--scenario idle` and a fresh filename. Choose `active`, `idle`, `library`, `browser`, `replay` or `fixture` as appropriate. The optional `--sha256` labels the run with a **declared** build hash; verify it separately. A 301-frame capture includes the first baseline and 300 timed intervals. Use the measured `at_s` and `collection_s` for timing, not the requested interval.

## Interpreting the receipt

- PID and creation time distinguish instances internally. The report uses anonymous aliases such as `P1` and `P2`. It doesn't request command lines, working directories, file lists or environment variables.
- The first frame has no deltas. A changed process set, lost counter or decrease yields `null` for affected intervals, **not zero**. Review each metric's missing count. A disappeared root ends capture. A failed frame is not combined into the next interval.
- `cpu_pct_one_core` is summed user + system CPU time divided by observed wall time, multiplied by 100. It can exceed 100 on a multicore system. Cumulative process counters exclude child times; descendants have their own rows.
- `rss_bytes` sums resident sets and can double-count shared pages. Compare it with unique resident memory (USS), proportional resident memory (PSS) or Windows private commit when provided. These are not interchangeable. Unsupported metrics stay null.
- I/O fields are per-interval process counter deltas. Their meaning varies by OS; Windows process I/O may include non-disk traffic. Context switches are **not** wakeups. The tool does not measure network, GPU, drivers, latency, playback accuracy or delivery.
- Very short-lived processes can fall between snapshots. Reparented processes and separately running services can be missed. Use a dedicated system tracer to check those gaps. A successful run does not make a release claim.
- Exit code **0** means a continuous sampled CPU series; **1** means an incomplete series with a saved receipt; **2** indicates invalid input or an unavailable workload/output. The sampler never stops the measured applications.
- Record each product's exact build and settings separately. Preserve justified exclusions. Report raw trials plus the median and spread of the individual runs, not a single favorable interval. On Windows the harness itself still needs a native verification run.

## Linux instrument check · 2026-12-13

Five consecutive runs of the debug Rust test `mpv::tests::real_mpv_to_sqlite` on Linux x86-64, with Python 3.12.16, psutil 7.2.2 and mpv 0.40.0. The 16-second synthetic clip played with null audio/video output. Each test required one Watching event and one Watched event in an in-memory SQLite library. The two observed processes were the test executable and its mpv child. The sampler was outside the tree.

| Trial | First watched (credited ms) | Last credited ms | Median summed RSS, bytes | Mean CPU, one core |
| --- | ---: | ---: | ---: | ---: |
| 1 | 8,000 | 15,545 | 72,470,528 | 15.13% |
| 2 | 8,001 | 15,539 | 72,904,704 | 13.42% |
| 3 | 8,153 | 15,545 | 73,437,184 | 13.66% |
| 4 | 8,000 | 15,546 | 73,728,000 | 13.28% |
| 5 | 8,000 | 15,917 | 74,477,568 | 12.69% |

All five tests passed. The median run measured **73,437,184 bytes** of summed resident memory and **13.42% of one CPU core**. CPU is the total sampled process CPU delta divided by actual elapsed time, **not** the median of the instantaneous percentages. Each measurement contains the first 13 frames at nominal one-second intervals, including startup work but **not the entire clip**. The test continued to the end. Final coverage undercounted by 83–461 ms. A full-view 100% threshold is therefore not established by these results.

**Not** an isolated idle tracker, retail desktop, Windows result, disk-backed library, or product comparison. The checkout was under concurrent build load. No GPU, network, drivers or remote sync observations. Later commits and other inputs need fresh tests.

- Detector source: `df5ce81baa05d53cba3a4d9477eef4644e1a68b4` (independent development revision).
- Test binary SHA-256: `2358895eb2eb3e6c4e69d687280b043cbbf1ea69308ec3d570b5913b4375fe85`.
- mpv SHA-256: `5457be986de69e315e78300ea08b99b2716127ce52b654e9fe18aff057f78eac`.
- Clip SHA-256: `dfd3adc0ae7087e84207829e06a41b7e6763b5448a5c7bde46c254003eb83118`.

The five anonymized JSON files under `scripts/profile/evidence/` contain all sampled counters, a hash of the original serialized receipt, and the first and last viewing checkpoints. The test suite verifies each receipt and recomputes the reported medians. To rerun, compile the detector test executable with `cargo test --locked -p miru-detection --no-run`, then assign its path to `detector`. Use the reviewed build only. From Bash with FFmpeg and mpv available:

```sh
set -eu
work=$(mktemp -d)
export MIRU_MPV_FIXTURE="$work/MiruSync.fixture.S01E01.mp4"
bash scripts/make-playback-fixture.sh "$MIRU_MPV_FIXTURE"
digest=$(sha256sum "$detector" | cut -d' ' -f1)
for n in 1 2 3 4 5; do
  "$detector" --ignored --exact mpv::tests::real_mpv_to_sqlite --nocapture >"$work/$n.log" 2>&1 &
  worker=$!
  python3 scripts/profile/tree.py --pid "$worker" --samples 13 --interval 1 --scenario fixture --sha256 "$digest" --out "$work/$n.json"
  wait "$worker"
  grep '1 passed; 0 failed' "$work/$n.log"
done
```

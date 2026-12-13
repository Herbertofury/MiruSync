"""Matched, operator-supervised Windows TV tracker trials. No app or account control."""
from __future__ import annotations

import argparse
from datetime import datetime
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import sys

import tree


SCHEMA = "mirusync.windows-pair.v1"
PRODUCTS = ("mirusync", "simkl-tv")
EXPECTED = {"idle": "idle-clean", "active": "one-correct-at-70"}
MODES = ("local-only", "test-provider")
FRAMES = 301
MIN_PAIRS = 5
METRICS = ("cpu_pct_one_core", "rss_bytes", "uss_bytes", "private_commit_bytes",
           "read_bytes_per_s", "write_bytes_per_s", "context_switches_per_s")


def digest(value):
    if not isinstance(value, str) or not re.fullmatch("[a-fA-F0-9]{64}", value):
        raise ValueError("Expected a SHA-256 digest.")
    return value.lower()


def confirm(prompt):
    try:
        return input(prompt).strip().lower()
    except (EOFError, KeyboardInterrupt):
        return ""


def capture(args):
    if platform.system() != "Windows":
        raise ValueError("Native Windows required. Linux examples are not competitor runs.")
    args.pid = [args.tracker_pid, args.player_pid, *args.helper_pid]
    if len(set(args.pid)) != len(args.pid) or any(not 0 < pid < 2**32 for pid in args.pid):
        raise ValueError("Choose distinct tracker, player and optional detached helper PIDs.")
    if args.trial < 1:
        raise ValueError("Number trials from 1.")
    if args.out.exists() or args.out.is_symlink() or not args.out.parent.is_dir():
        raise ValueError("Use a new receipt inside a private directory.")
    args.samples, args.interval = FRAMES, 1.0
    raw = tree.capture(args, label_roots=True)
    expected = EXPECTED[args.scenario]
    print("Capture complete. Check root ownership, detached helpers, settings and outcomes.")
    reviewed = confirm("Type verified only if the complete user-mode scope and plan matched: ")
    result = confirm(f"Observed result ({expected}, missed, wrong-title, duplicate, premature, "
                     "unsupported, interrupted, unknown): ")
    if result not in (expected, "missed", "wrong-title", "duplicate", "premature",
                      "unsupported", "interrupted"):
        result = "unknown"
    positions = None
    if args.scenario == "active" and result == expected:
        tokens = confirm("Player positions in ms: duration start end first-completion (space-separated): ").split()
        if len(tokens) == 4 and all(re.fullmatch("[0-9]{1,12}", t) for t in tokens):
            positions = list(map(int, tokens))
    # Never persist free-form responses, paths or PID values.
    receipt = {
        "schema": SCHEMA, "product": args.product, "trial": args.trial,
        "profile": {"plan_sha256": args.plan_sha256, "player_sha256": args.player_sha256,
                    "episode_sha256": args.episode_sha256, "mode": args.mode,
                    "windows_build": platform.version()},
        "operator_verified_scope": reviewed == "verified", "operator_result": result,
        "player_positions_ms": positions, "capture": raw,
    }
    data = json.dumps(receipt, indent=2, allow_nan=False) + "\n"
    fd = os.open(args.out, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
        f.write(data)
    print("Saved receipt. Root alias order: tracker, player, detached helpers.")
    if reviewed != "verified" or result != expected:
        return 1
    try:
        elapsed, _ = measured(raw)
        coverage(receipt, elapsed)
    except ValueError as exc:
        print("Preserved ineligible run:", exc, file=sys.stderr)
        return 1
    return 0


def number(value):
    return type(value) in (int, float) and math.isfinite(value) and value >= 0


def measured(raw):
    """Recompute every metric from atomic counters, never trust summary or success flags."""
    frames = raw["frames"]
    if (raw["schema"] != "mirusync.process-tree.v1" or raw["os"] != "Windows"
            or raw["requested_frames"] != FRAMES or raw["requested_interval_s"] != 1
            or len(frames) != FRAMES):
        raise ValueError("Need 301 Windows frames at a nominal one second.")
    roots = raw["selected_root_aliases"]
    if (len(roots) < 2 or len(roots) != raw["roots"] or len(set(roots)) != len(roots)
            or any(not isinstance(a, str) or not re.fullmatch(r"P[1-9]\d*", a) for a in roots)):
        raise ValueError("Missing distinct tracker, player or helper roots.")
    previous = None
    series = []
    for f in frames:
        rows = f["processes"]
        if (f["complete"] is not True or f["root_unavailable"] is not False or f["skipped"] != 0
                or not set(roots).issubset(rows) or not number(f["at_s"])
                or not number(f["collection_s"]) or f["collection_s"] > 0.5):
            raise ValueError("Incomplete roots, unavailable counters or slow sampling.")
        if previous and not 0.9 <= f["at_s"] - previous["at_s"] <= 1.5:
            raise ValueError("Timing gap in samples.")
        for row in rows.values():
            for field in tree.GAUGES + tree.COUNTERS:
                if row[field] is not None and not number(row[field]):
                    raise ValueError("Invalid raw counter.")
        frame = tree.metrics(f, previous)
        if frame["rss_bytes"] is None or (previous and frame["cpu_pct_one_core"] is None):
            raise ValueError("Changed process tree, missing RSS or invalid CPU delta.")
        series.append(frame)
        previous = f
    elapsed = frames[-1]["at_s"] - frames[0]["at_s"]
    if abs(elapsed - 300) > 15:
        raise ValueError("Measurement duration outside the five-minute tolerance.")
    cpu = sum(frames[-1]["processes"][a]["cpu_s"] - r["cpu_s"]
              for a, r in frames[0]["processes"].items())
    values = {"cpu_pct_one_core": 100 * cpu / elapsed}
    for key in ("rss_bytes", "uss_bytes", "private_commit_bytes"):
        data = [s[key] for s in series]
        values[key] = statistics.median(data) if None not in data else None
    for key in ("read_bytes", "write_bytes", "context_switches"):
        data = [s[key] for s in series[1:]]
        values[key + "_per_s"] = sum(data) / elapsed if None not in data else None
    return elapsed, values


def coverage(doc, elapsed):
    values = doc["player_positions_ms"]
    if doc["capture"]["scenario"] == "idle":
        if values is not None:
            raise ValueError("Idle trials must not have playback.")
        return None
    if (not isinstance(values, list) or len(values) != 4
            or any(type(v) is not int or v < 0 for v in values)):
        raise ValueError("Missing observed episode positions.")
    duration, start, end, mark = values
    if not (start * 10 < duration * 7 <= mark * 10 and mark <= end <= duration):
        raise ValueError("Episode not observed across 70%, or premature completion.")
    if abs(end - start - elapsed * 1000) > 3000:
        raise ValueError("Position change does not match continuous 1x playback.")
    return {"duration_ms": duration, "start_ms": start, "end_ms": end, "first_completion_ms": mark}


def spread(data):
    if None in data:
        return None
    return {"min": min(data), "median": statistics.median(data), "max": max(data)}


def compare(receipts):
    """One campaign, both scenarios, alternating products; reject unmatched or failed cases."""
    runs, builds, windows, root_counts = {}, {}, [], {}
    starts, durations = [], set()
    common = None
    for doc in receipts:
        raw, profile = doc["capture"], doc["profile"]
        product, trial, scenario = doc["product"], doc["trial"], raw["scenario"]
        if (doc["schema"] != SCHEMA or product not in PRODUCTS or scenario not in EXPECTED
                or type(trial) is not int or trial < 1):
            raise ValueError("Unrecognized product, trial, scenario or schema.")
        if doc["operator_verified_scope"] is not True or doc["operator_result"] != EXPECTED[scenario]:
            raise ValueError(f"{product} {scenario} trial {trial}: unverified scope or outcome.")
        identity = (digest(profile["plan_sha256"]), digest(profile["player_sha256"]),
                    digest(profile["episode_sha256"]), profile["mode"],
                    profile["windows_build"], raw["architecture"], raw["psutil"])
        if profile["mode"] not in MODES or not all(identity) or (common and common != identity):
            raise ValueError("Unmatched machine, player, episode, account mode or plan.")
        common = identity
        build = digest(raw["declared_artifact_sha256"])
        if builds.setdefault(product, build) != build:
            raise ValueError("Product build changed during the campaign.")
        key = (trial, scenario, product)
        if key in runs:
            raise ValueError("Duplicate trial; use all runs from one campaign.")
        span, values = measured(raw)
        scope = (product, scenario)
        if root_counts.setdefault(scope, raw["roots"]) != raw["roots"]:
            raise ValueError("Selected root count changed for the same product and scenario.")
        observed = coverage(doc, span)
        if observed:
            starts.append(observed["start_ms"])
            durations.add(observed["duration_ms"])
        try:
            instant = datetime.fromisoformat(raw["started_utc"])
        except ValueError:
            raise ValueError("Invalid trial clock.") from None
        if instant.utcoffset() is None:
            raise ValueError("Missing clock offset.")
        start = instant.timestamp()
        end = start + raw["frames"][-1]["at_s"] + raw["frames"][-1]["collection_s"] / 2
        windows.append((start, end))
        runs[key] = {"elapsed_s": span, "processes": len(raw["frames"][0]["processes"]),
                     "roots": raw["roots"], "start": start, "observed": observed, "metrics": values}
    count = len(runs) // 4
    if count < MIN_PAIRS or len(runs) % 4 or len(set(builds.values())) != 2:
        raise ValueError("Require distinct builds and at least five complete pairs per scenario.")
    if len(durations) != 1 or max(starts) - min(starts) > 2000:
        raise ValueError("Episode duration or active start position changed.")
    windows.sort()
    if any(a[1] > b[0] for a, b in zip(windows, windows[1:])):
        raise ValueError("Overlapping or reused observation windows.")
    result = {}
    for scenario in EXPECTED:
        pairs = []
        last = -math.inf
        for n in range(1, count + 1):
            if any((n, scenario, p) not in runs for p in PRODUCTS):
                raise ValueError("Missing paired run or nonconsecutive trial number.")
            a, b = (runs[n, scenario, p] for p in PRODUCTS)
            first, second = (a, b) if n % 2 else (b, a)
            if not last < first["start"] < second["start"]:
                raise ValueError("Alternate order: MiruSync first on odd trials, SIMKL on even.")
            last = second["start"]
            if abs(a["elapsed_s"] - b["elapsed_s"]) > 0.02 * min(a["elapsed_s"], b["elapsed_s"]):
                raise ValueError("Paired durations differ by more than 2%.")
            pairs.append({PRODUCTS[0]: a, PRODUCTS[1]: b})
        summary = {}
        for metric in METRICS:
            left, right = ([pair[p]["metrics"][metric] for pair in pairs] for p in PRODUCTS)
            summary[metric] = {PRODUCTS[0]: spread(left), PRODUCTS[1]: spread(right),
                               "paired_mirusync_minus_simkl": spread(
                                   [None if a is None or b is None else a-b for a, b in zip(left, right)])}
        result[scenario] = {"pairs": pairs, "summary": summary}
    return {"schema": "mirusync.windows-pair-report.v1", "builds": builds,
            "plan_sha256": common[0], "player_sha256": common[1], "episode_sha256": common[2],
            "mode": common[3], "windows_build": common[4], "architecture": common[5],
            "psutil": common[6], "scope": "User-mode tracker + player + selected helpers and descendants",
            "limitations": ["Operator-attested outcomes and declared hashes, not independently verified",
                            "No driver, GPU, wakeup, latency, network or sync-cost attribution",
                            "Between-sample processes may be missed; RSS can double-count shared pages",
                            "Windows I/O counters are not disk-only. No overall winner inferred."],
            "scenarios": result}


def brief(report):
    def cell(stats):
        if stats is None:
            return "unmeasured"
        return f"{stats['median']:.6g} [{stats['min']:.6g} .. {stats['max']:.6g}]"

    print(report["scope"], "|", report["mode"])
    print("Median [min .. max]; paired delta = MiruSync minus SIMKL TV Tracker.")
    for name, group in report["scenarios"].items():
        print(f"\n{name} | {len(group['pairs'])} pairs")
        print("metric | MiruSync | SIMKL TV Tracker | paired delta")
        for metric, stats in group["summary"].items():
            print(" | ".join([metric] + [cell(stats[key]) for key in (*PRODUCTS, "paired_mirusync_minus_simkl")]))
    print()
    for line in report["limitations"]:
        print(line)


def read_receipts(directory):
    for path in sorted(directory.glob("*.json")):
        if path.is_symlink() or not path.is_file():
            raise ValueError("Use only regular receipt files in one campaign directory.")
        yield json.loads(path.read_text(encoding="utf-8"))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    subs = parser.add_subparsers(dest="command", required=True)
    run = subs.add_parser("capture")
    run.add_argument("--tracker-pid", type=int, required=True, help="main user-mode tracker")
    run.add_argument("--player-pid", type=int, required=True)
    run.add_argument("--helper-pid", type=int, action="append", default=[])
    run.add_argument("--product", choices=PRODUCTS, required=True)
    run.add_argument("--trial", type=int, required=True)
    run.add_argument("--mode", choices=MODES, required=True)
    run.add_argument("--scenario", choices=EXPECTED, required=True)
    run.add_argument("--build-sha256", dest="sha256", type=digest, required=True)
    for field in ("episode", "player", "plan"):
        run.add_argument(f"--{field}-sha256", type=digest, required=True)
    run.add_argument("--out", type=Path, required=True)
    report = subs.add_parser("compare")
    report.add_argument("directory", type=Path, help="one campaign of *.json receipts only")
    report.add_argument("--brief", action="store_true", help="readable medians and ranges instead of JSON")
    args = parser.parse_args(argv)
    try:
        if args.command == "capture":
            return capture(args)
        if not args.directory.is_dir():
            raise ValueError("Expected a campaign directory.")
        result = compare(read_receipts(args.directory))
        if args.brief:
            brief(result)
        else:
            print(json.dumps(result, indent=2, allow_nan=False))
        return 0
    except (OSError, tree.psutil.Error, KeyError, TypeError, AttributeError, ValueError, OverflowError) as exc:
        print("Not comparable:", str(exc) if type(exc) is ValueError else "invalid or unavailable receipt or process",
              file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())

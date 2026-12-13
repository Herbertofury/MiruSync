"""Offline sampling for an explicitly selected benchmark workload, never the app runtime."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import json
import math
import os
from pathlib import Path
import platform
import re
import statistics
import sys
import time

import psutil

# Each process exposes cumulative counters. Never include child CPU in parent CPU.
GAUGES = ("rss_bytes", "uss_bytes", "pss_bytes", "private_commit_bytes")
COUNTERS = ("cpu_s", "read_bytes", "write_bytes", "context_switches")
MISSING = (psutil.Error, OSError, NotImplementedError, AttributeError)


def optional(read):
    try:
        return read()
    except MISSING:
        return None


def process_row(process):
    """Read only resource counters. No cmdline, filenames, titles or environment."""
    with process.oneshot():
        memory = process.memory_info()
        times = process.cpu_times()
        footprint = optional(process.memory_full_info)
        io = optional(process.io_counters)
        context = optional(process.num_ctx_switches)
        return {
            "rss_bytes": memory.rss,
            "uss_bytes": getattr(footprint, "uss", None),
            "pss_bytes": getattr(footprint, "pss", None),
            "private_commit_bytes": getattr(memory, "private", None) if sys.platform == "win32" else None,
            "cpu_s": times.user + times.system,
            "read_bytes": getattr(io, "read_bytes", None),
            "write_bytes": getattr(io, "write_bytes", None),
            "context_switches": context.voluntary + context.involuntary if context else None,
        }


def total(rows, key):
    values = [row[key] for row in rows.values()]
    if not values or any(v is None or v < 0 for v in values):
        return None
    return sum(values)


def interval(before, after, elapsed):
    """Reject ambiguous deltas rather than losing a child or counting a reused PID."""
    if elapsed <= 0 or not before or set(before) != set(after):
        return None
    for key in COUNTERS:
        if any(before[tag][key] is None or after[tag][key] is None
               or after[tag][key] < before[tag][key] or before[tag][key] < 0 for tag in before):
            yield key, None
        else:
            yield key, sum(after[tag][key] - before[tag][key] for tag in before)


def metrics(frame, previous):
    rows = frame["processes"]
    values = {name: total(rows, name) if frame["complete"] else None for name in GAUGES}
    deltas = {}
    if frame["complete"] and previous and previous["complete"]:
        elapsed = frame["at_s"] - previous["at_s"]
        deltas = dict(interval(previous["processes"], rows, elapsed))
        if deltas.get("cpu_s") is not None:
            deltas["cpu_pct_one_core"] = 100 * deltas["cpu_s"] / elapsed
    for name in ("cpu_pct_one_core", "read_bytes", "write_bytes", "context_switches"):
        values[name] = deltas.get(name)
    return values


class Observer:
    """Alias processes by (pid, creation time) within one receipt, never serialize either."""

    def __init__(self, roots):
        self.roots = roots
        self.aliases = {}

    def sample(self, start):
        before = time.monotonic()
        rows = {}
        skipped = 0
        stopped = False
        selected = []
        for root in self.roots:
            if not root.is_running():
                stopped = True
                continue
            selected.append(root)
            try:
                selected.extend(root.children(recursive=True))
            except MISSING:
                skipped += 1
        for process in selected:
            if process.pid == os.getpid():
                raise ValueError("The sampler is inside the workload. Use a separate terminal.")
            try:
                if not process.is_running() or process.status() == psutil.STATUS_ZOMBIE:
                    raise psutil.NoSuchProcess(process.pid)
                key = (process.pid, process.create_time())
                alias = self.aliases.setdefault(key, f"P{len(self.aliases) + 1}")
                if alias in rows:
                    continue  # a helper tree may overlap a selected application tree
                row = process_row(process)
                if not process.is_running():
                    raise psutil.NoSuchProcess(process.pid)
                rows[alias] = row
            except MISSING:
                if process in self.roots:
                    stopped = True
                skipped += 1
        after = time.monotonic()
        return {
            "at_s": (before + after) / 2 - start,
            "collection_s": after - before,
            "complete": not stopped and not skipped,
            "root_unavailable": stopped,
            "skipped": skipped,
            "processes": rows,
        }


def summarize(frames):
    result = {}
    for key in frames[0]["tree"]:
        data = [f["tree"][key] for f in frames if f["tree"][key] is not None]
        result[key] = {
            "samples": len(data),
            "missing": len(frames) - len(data) - int(key not in GAUGES),
            "min": min(data) if data else None,
            "median": statistics.median(data) if data else None,
            "max": max(data) if data else None,
        }
    return result


def capture(args, *, label_roots=False):
    roots = [psutil.Process(pid) for pid in dict.fromkeys(args.pid)]
    # Preserve caller order even if one selected root is another's child.
    # Keep PID and creation time private; only expose anonymous aliases.
    keys = [(p.pid, p.create_time()) for p in roots] if label_roots else []
    observer = Observer(roots)
    frames = []
    started = datetime.now(timezone.utc).isoformat()
    start = time.monotonic()
    previous = None
    for _ in range(args.samples):
        if previous is not None:
            # Avoid bursts if a large tree takes longer to inspect than requested.
            delay = start + previous["at_s"] + args.interval - time.monotonic()
            if delay > 0:
                time.sleep(delay)
        frame = observer.sample(start)
        frame["tree"] = metrics(frame, previous)
        frames.append(frame)
        previous = frame
        if frame["root_unavailable"]:
            break
    summary = summarize(frames)
    stable = (len(frames) == args.samples
              and all(f["complete"] for f in frames)
              and summary["cpu_pct_one_core"]["missing"] == 0)
    receipt = {
        "schema": "mirusync.process-tree.v1",
        "started_utc": started,
        "os": platform.system(),
        "architecture": platform.machine(),
        "psutil": psutil.__version__,
        "scenario": args.scenario,
        "declared_artifact_sha256": args.sha256,
        "roots": len(roots),
        "requested_frames": args.samples,
        "requested_interval_s": args.interval,
        "continuous_cpu_samples": stable,
        "unmeasured": ["GPU", "wakeups", "network", "drivers", "detached helpers not selected",
                       "processes between samples", "playback accuracy", "provider delivery"],
        "summary": summary,
        "frames": frames,
    }
    if label_roots:
        receipt["selected_root_aliases"] = [observer.aliases.get(key) for key in keys]
    return receipt


def cli(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", action="append", type=int, required=True,
                        help="PID of an authorized test workload; repeat for detached helpers")
    parser.add_argument("--samples", type=int, default=301, help="frames, including the baseline")
    parser.add_argument("--interval", type=float, default=1.0, help="seconds between samples")
    parser.add_argument("--scenario", choices=["idle", "active", "library", "browser", "replay", "fixture"],
                        required=True)
    parser.add_argument("--sha256", help="declared SHA-256 of the measured build; not verified here")
    parser.add_argument("--out", required=True, type=Path, help="new private JSON receipt")
    args = parser.parse_args(argv)
    if any(pid <= 0 or pid >= 2**32 for pid in args.pid):
        parser.error("Use positive process IDs.")
    if args.samples < 2 or not math.isfinite(args.interval) or not 0.1 <= args.interval <= 3600:
        parser.error("Use at least 2 samples and an interval from 0.1 to 3600 seconds.")
    if args.sha256 and not re.fullmatch(r"[A-Fa-f0-9]{64}", args.sha256):
        parser.error("The artifact hash must contain 64 hexadecimal characters.")
    if args.out.exists() or args.out.is_symlink() or not args.out.parent.is_dir():
        parser.error("Choose a new file inside an existing private directory.")
    try:
        report = capture(args)
        encoded = json.dumps(report, indent=2, allow_nan=False) + "\n"
        fd = os.open(args.out, os.O_CREAT | os.O_WRONLY | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as output:
            output.write(encoded)
    except psutil.Error:
        parser.error("A selected process is unavailable. Check that your test is running.")
    except OSError:
        parser.error("Cannot capture the process tree or write the new receipt.")
    except ValueError as exc:
        parser.error(str(exc))
    print(f"{len(report['frames'])} frames. Inspect the per-metric counts and unmeasured list.")
    if not report["continuous_cpu_samples"]:
        print("Interrupted or changing tree. CPU series has gaps; do not claim a complete trial.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(cli())

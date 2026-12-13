"""No network or real personal data: create and sample only disposable child processes."""
import argparse
import hashlib
import statistics
from contextlib import contextmanager, redirect_stderr
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import tree


@contextmanager
def synthetic_pair():
    # stdin pipes close the fixture without signalling any other application.
    prog = """
import subprocess, sys
p = subprocess.Popen([sys.executable, '-c', 'import sys; sys.stdin.read()'], stdin=subprocess.PIPE)
print(p.pid, flush=True)
try:
    sys.stdin.read()
finally:
    p.stdin.close()
    p.wait(timeout=5)
"""
    with subprocess.Popen([sys.executable, "-c", prog, "fixture-private-value"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as parent:
        try:
            yield parent.pid, int(parent.stdout.readline())
        finally:
            parent.stdin.close()
            parent.wait(timeout=10)


def make_frame(t, cpu=0, extra=False):
    row = dict.fromkeys(tree.COUNTERS + tree.GAUGES, 0)
    row.update(cpu_s=cpu, rss_bytes=101, uss_bytes=80, pss_bytes=90, private_commit_bytes=None)
    return dict(at_s=t, complete=True, processes={"P1": row, **({"P2": row.copy()} if extra else {})})


class ResourceTests(unittest.TestCase):
    def test_cpu_is_not_limited_to_one_core_and_baseline_is_unknown(self):
        first = make_frame(1, 100, True)
        second = make_frame(3, 101.5, True)
        first["tree"] = tree.metrics(first, None)
        second["tree"] = tree.metrics(second, first)
        self.assertIsNone(first["tree"]["cpu_pct_one_core"])
        self.assertEqual(second["tree"]["cpu_pct_one_core"], 150)
        self.assertEqual(second["tree"]["rss_bytes"], 202)
        self.assertIsNone(second["tree"]["private_commit_bytes"])
        result = tree.summarize([first, second])
        self.assertEqual(result["cpu_pct_one_core"]["samples"], 1)
        self.assertEqual(result["cpu_pct_one_core"]["missing"], 0)
        self.assertIsNone(result["private_commit_bytes"]["median"])

    def test_changed_tree_or_reused_pid_cannot_fabricate_delta(self):
        first = make_frame(1, 100)
        second = make_frame(2, 100, True)
        self.assertIsNone(tree.metrics(second, first)["cpu_pct_one_core"])
        self.assertIsNone(tree.metrics(first, second)["read_bytes"])
        second["processes"].pop("P1")
        self.assertIsNone(tree.metrics(second, first)["cpu_pct_one_core"])

    def test_unknown_and_reset_counters_are_not_zero(self):
        first, second = make_frame(1, 5, True), make_frame(2, 4, True)
        second["processes"]["P1"]["read_bytes"] = None
        second["processes"]["P2"]["uss_bytes"] = None
        observed = tree.metrics(second, first)
        for key in ["cpu_pct_one_core", "read_bytes", "uss_bytes"]:
            self.assertIsNone(observed[key])
        self.assertEqual(observed["write_bytes"], 0)
        first["complete"] = False
        self.assertIsNone(tree.metrics(second, first)["write_bytes"])
        self.assertIsNone(tree.metrics(first, None)["rss_bytes"])

    def test_non_positive_interval_cannot_produce_cpu_percentage(self):
        first = make_frame(1)
        self.assertIsNone(tree.metrics(make_frame(1, 5), first)["cpu_pct_one_core"])

    def test_existing_file_invalid_pid_and_interval_are_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            dest = Path(folder) / "receipt.json"
            common = ["--out", str(dest), "--scenario", "fixture", "--samples", "2"]
            bad = [["--pid", "0"], ["--pid", "1", "--interval", "nan"],
                   ["--pid", "1", "--samples", "1"], ["--pid", "1", "--sha256", "not-a-hash"]]
            for args in bad:
                with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                    tree.cli(common + args)
            self.assertFalse(dest.exists())
            dest.write_text("keep", encoding="utf-8")
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                tree.cli(common + ["--pid", "1"])
            self.assertEqual(dest.read_text(encoding="utf-8"), "keep")

    def test_five_linux_fixture_receipts_recompute_from_raw_frames(self):
        directory = Path(__file__).parent / "evidence"
        rss, cpu, thresholds, ends = [], [], [], []
        for n in range(1, 6):
            trial = json.loads((directory / f"mpv-{n}.json").read_text(encoding="utf-8"))
            capture = trial["receipt"]
            raw = (json.dumps(capture, indent=2) + "\n").encode()
            self.assertEqual(hashlib.sha256(raw).hexdigest(), trial["original_json_sha256"])
            self.assertTrue(trial["passed"])
            self.assertEqual(trial["trial"], n)
            frames = capture["frames"]
            self.assertEqual(len(frames), 13)
            previous = None
            for frame in frames:
                self.assertTrue(frame["complete"])
                self.assertEqual(set(frame["processes"]), {"P1", "P2"})
                self.assertEqual(tree.metrics(frame, previous), frame["tree"])
                previous = frame
            self.assertEqual(tree.summarize(frames), capture["summary"])
            rss.append(capture["summary"]["rss_bytes"]["median"])
            elapsed = frames[-1]["at_s"] - frames[0]["at_s"]
            delta = tree.total(frames[-1]["processes"], "cpu_s") - tree.total(frames[0]["processes"], "cpu_s")
            cpu.append(round(100 * delta / elapsed, 2))
            thresholds.append(trial["first_watched_ms"])
            ends.append(trial["end_viewed_ms"])
        self.assertEqual(statistics.median(rss), 73437184)
        self.assertEqual(statistics.median(cpu), 13.42)
        self.assertEqual((min(thresholds), max(thresholds)), (8000, 8153))
        self.assertEqual((min(ends), max(ends)), (15539, 15917))

    def test_sampler_must_not_profile_itself(self):
        with self.assertRaisesRegex(ValueError, "separate terminal"):
            tree.capture(argparse.Namespace(pid=[os.getpid()], samples=2, interval=0.1))

    def test_real_tree_deduplicates_roots_without_exporting_command_lines(self):
        with tempfile.TemporaryDirectory() as folder, synthetic_pair() as (parent, child):
            path = Path(folder) / "receipt.json"
            args = ["--pid", str(parent), "--pid", str(child), "--pid", str(parent),
                    "--samples", "3", "--interval", "0.1", "--scenario", "fixture",
                    "--out", str(path), "--sha256", "a"*64]
            self.assertEqual(tree.cli(args), 0)
            content = path.read_text(encoding="utf-8")
            self.assertNotIn("fixture-private-value", content)
            for key in ("pid", "name", "cmdline", "exe", "environ", "username"):
                self.assertNotIn(f'"{key}":', content)
            report = json.loads(content)
            self.assertEqual(report["roots"], 2)
            self.assertTrue(report["continuous_cpu_samples"])
            self.assertEqual(len(report["frames"]), 3)
            for frame in report["frames"]:
                self.assertEqual(set(frame["processes"]), {"P1", "P2"})
                self.assertGreater(frame["tree"]["rss_bytes"], 0)
            if os.name == "posix":
                self.assertEqual(path.stat().st_mode & 0o777, 0o600)


if __name__ == "__main__":
    unittest.main()

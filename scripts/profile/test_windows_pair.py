"""Invented Windows counters test the comparator, not Windows or either tracker."""
import argparse
from contextlib import redirect_stderr, redirect_stdout
from datetime import datetime, timedelta, timezone
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import tree
from test_tree import synthetic_pair
import windows_pair as pair


def receipt(product="mirusync", scenario="idle", n=1, slot=0):
    start = datetime(2026, 1, 1, tzinfo=timezone.utc) + timedelta(minutes=slot*6)
    frames = []
    for i in range(301):
        processes = {}
        # Cumulative offsets deliberately large; only differences count.
        for alias, speed in (("P1", 0.5 if product == "mirusync" else 0.75),
                             ("P2", 1.0), ("P3", 0.25)):
            processes[alias] = {
                "rss_bytes": 123, "uss_bytes": 100, "pss_bytes": None, "private_commit_bytes": 150,
                "cpu_s": 987 + i*speed, "read_bytes": 1000 + i*10, "write_bytes": i*3,
                "context_switches": None,
            }
        frames.append({"at_s": i + 0.01, "collection_s": 0.02, "complete": True,
                       "root_unavailable": False, "skipped": 0, "processes": processes,
                       "tree": {"cpu_pct_one_core": 0}})
    return {
        "schema": pair.SCHEMA, "trial": n, "product": product, "operator_verified_scope": True,
        "operator_result": pair.EXPECTED[scenario],
        "player_positions_ms": [600000, 300000, 600000, 420000] if scenario == "active" else None,
        "profile": {"plan_sha256": "a"*64, "player_sha256": "b"*64, "episode_sha256": "c"*64,
                    "windows_build": "10.0.00000", "mode": "local-only"},
        "capture": {"schema": "mirusync.process-tree.v1", "started_utc": start.isoformat(),
                    "scenario": scenario, "architecture": "AMD64", "os": "Windows",
                    "psutil": "7.2.2", "roots": 2, "selected_root_aliases": ["P1", "P3"],
                    "requested_interval_s": 1.0, "requested_frames": 301, "frames": frames,
                    "declared_artifact_sha256": ("d" if product == "mirusync" else "e") * 64,
                    "continuous_cpu_samples": True, "summary": {"rss_bytes": 0}},
    }


def campaign():
    runs = []
    for n in range(1, 6):
        for scenario in pair.EXPECTED:
            for product in pair.PRODUCTS if n % 2 else reversed(pair.PRODUCTS):
                runs.append(receipt(product, scenario, n, len(runs)))
    return runs


class PairedTests(unittest.TestCase):
    def test_anonymous_overlapping_roots_preserve_order(self):
        with synthetic_pair() as (parent, child):
            args = argparse.Namespace(pid=[child, parent], samples=3, interval=0.1,
                                      scenario="fixture", sha256=None)
            raw = tree.capture(args, label_roots=True)
        self.assertEqual(raw["selected_root_aliases"], ["P1", "P2"])
        self.assertTrue(all(len(f["processes"]) == 2 for f in raw["frames"]))
        self.assertNotIn("fixture-private-value", json.dumps(raw))
        self.assertNotIn('"pid"', json.dumps(raw))

    def test_campaign_uses_raw_deltas_and_preserves_unknown_fields(self):
        runs = campaign()
        runs[0]["capture"]["frames"][30]["processes"]["P1"]["uss_bytes"] = None
        out = pair.compare(reversed(runs))
        idle = out["scenarios"]["idle"]
        self.assertEqual(len(idle["pairs"]), 5)
        summary = idle["summary"]
        cpu = summary["cpu_pct_one_core"]
        self.assertEqual(cpu["mirusync"]["median"], 175)
        self.assertEqual(cpu["paired_mirusync_minus_simkl"]["median"], -25)
        self.assertEqual(summary["rss_bytes"]["simkl-tv"]["median"], 369)
        self.assertEqual(summary["read_bytes_per_s"]["mirusync"]["median"], 30)
        self.assertIsNone(summary["context_switches_per_s"]["mirusync"])
        self.assertIsNone(summary["uss_bytes"]["paired_mirusync_minus_simkl"])
        self.assertEqual(out["scenarios"]["active"]["summary"]["uss_bytes"]["mirusync"]["median"], 300)

    def test_missing_pairs_duplicates_order_and_overlap_are_rejected(self):
        runs = campaign()
        for bad in (runs[:-4], runs[:-1], runs + [runs[0]]):
            with self.assertRaises(ValueError):
                pair.compare(bad)
        a, b = runs[0]["capture"], runs[1]["capture"]
        a["started_utc"], b["started_utc"] = b["started_utc"], a["started_utc"]
        with self.assertRaisesRegex(ValueError, "Alternate"):
            pair.compare(runs)
        a["started_utc"] = b["started_utc"]
        with self.assertRaisesRegex(ValueError, "Overlapping"):
            pair.compare(runs)

    def test_mismatched_workload_or_unsupported_outcomes_block_comparison(self):
        runs = campaign()
        doc = runs[1]
        for where, key, wrong in (
                (doc, "operator_result", "unsupported"), (doc, "operator_verified_scope", False),
                (doc["capture"], "os", "Linux"), (doc["capture"], "architecture", "ARM64"),
                (doc["profile"], "plan_sha256", "9"*64), (doc["profile"], "mode", "test-provider"),
                (doc["profile"], "episode_sha256", "8"*64), (doc["profile"], "player_sha256", "7"*64)):
            good = where[key]
            where[key] = wrong
            with self.subTest(key=key), self.assertRaises(ValueError):
                pair.compare(runs)
            where[key] = good
        runs[4]["capture"]["declared_artifact_sha256"] = "3"*64
        with self.assertRaisesRegex(ValueError, "build changed"):
            pair.compare(runs)

    def test_churn_loss_and_clock_gaps_reject_even_if_receipt_claims_continuity(self):
        raw = receipt()["capture"]
        for key, bad in (("complete", False), ("at_s", 12), ("root_unavailable", True),
                         ("skipped", 1), ("collection_s", 0.9)):
            frame = raw["frames"][7]
            good = frame[key]
            frame[key] = bad
            with self.subTest(key=key), self.assertRaises(ValueError):
                pair.measured(raw)
            frame[key] = good
        row = raw["frames"][7]["processes"]["P1"]
        for invalid in (float("nan"), None, -1, 0):
            row["cpu_s"] = invalid
            with self.assertRaises(ValueError):
                pair.measured(raw)
        row["cpu_s"] = 990.5
        raw["frames"][7]["processes"].pop("P2")
        with self.assertRaisesRegex(ValueError, "Changed process tree"):
            pair.measured(raw)

    def test_premature_mark_seek_missing_observation_or_different_start_is_not_parity(self):
        doc = receipt(scenario="active")
        for positions in (None, [600000, 300000, 600000, 419999], [600000, 0, 600000, 420000]):
            doc["player_positions_ms"] = positions
            with self.assertRaises(ValueError):
                pair.coverage(doc, 300)
        runs = campaign()
        runs[2]["player_positions_ms"] = [600000, 280000, 580000, 420000]
        with self.assertRaisesRegex(ValueError, "start position"):
            pair.compare(runs)

    def test_campaign_files_produce_brief_or_json_but_bad_receipt_blocks_output(self):
        with tempfile.TemporaryDirectory() as folder:
            for i, doc in enumerate(campaign()):
                (Path(folder) / f"{i}.json").write_text(json.dumps(doc), encoding="utf-8")
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(pair.main(["compare", folder]), 0)
                self.assertEqual(json.loads(output.getvalue())["schema"], "mirusync.windows-pair-report.v1")
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(pair.main(["compare", folder, "--brief"]), 0)
                self.assertIn("active | 5 pairs", output.getvalue())
                self.assertIn("unmeasured", output.getvalue())
                self.assertIn("No overall winner", output.getvalue())
            (Path(folder) / "0.json").write_text("{", encoding="utf-8")
            with redirect_stdout(io.StringIO()) as output, redirect_stderr(io.StringIO()):
                self.assertEqual(pair.main(["compare", folder]), 2)
                self.assertEqual(output.getvalue(), "")

    def test_capture_rejects_live_non_windows_and_keeps_unreviewed_raw_evidence_private(self):
        with tempfile.TemporaryDirectory() as folder, redirect_stderr(io.StringIO()), redirect_stdout(io.StringIO()):
            out = Path(folder) / "trial.json"
            args = ["capture", "--product", "mirusync", "--scenario", "idle", "--trial", "1",
                    "--mode", "local-only", "--tracker-pid", "42", "--player-pid", "43",
                    "--build-sha256", "d"*64, "--player-sha256", "b"*64,
                    "--plan-sha256", "a"*64, "--episode-sha256", "c"*64, "--out", str(out)]
            with patch.object(pair.platform, "system", return_value="Linux"), patch.object(tree, "capture") as read:
                self.assertEqual(pair.main(args), 2)
                read.assert_not_called()
            with patch.object(pair.platform, "system", return_value="Windows"), \
                    patch.object(tree, "capture", return_value=receipt()["capture"]) as read, \
                    patch("builtins.input", side_effect=["private text", "private text"]):
                self.assertEqual(pair.main(args), 1)
                self.assertEqual(pair.main(args), 2)
                read.assert_called_once()
                text = out.read_text()
                self.assertNotIn("private text", text)
                self.assertEqual(json.loads(text)["operator_result"], "unknown")


if __name__ == "__main__":
    unittest.main()

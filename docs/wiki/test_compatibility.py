"""Local regression checks for target registration and promotion rules."""
import json
from unittest import TestCase, mock

if __package__:
    from . import compatibility as registry
else:
    import compatibility as registry


class RegistryTests(TestCase):
    def setUp(self):
        self.data = json.loads(registry.REGISTRY.read_text(encoding="utf-8"))
        self.brief = registry.read("project/BRIEF.md")
        self.groups = {g["id"]: g for g in self.data["groups"]}

    def invalid(self, reason):
        with self.assertRaisesRegex(ValueError, reason):
            registry.validate(self.data, self.brief)

    def test_ledger(self):
        self.assertEqual(registry.validate(self.data, self.brief), {
            "designed": 44, "verified-target": 1, "fixture-tested": 3
        })
        registry.sync()

    def test_added_site_in_brief(self):
        heading = "### Initial streaming platform targets\n\n"
        self.brief = self.brief.replace(heading, heading + "- New site\n")
        self.invalid("site names differ")

    def test_dropped_website_not_covered_by_account(self):
        self.groups["provider-web"]["entries"].pop()
        self.invalid("provider-web names differ")

    def test_drop_windows_mpv_preserve_linux(self):
        rows = self.groups["player"]["entries"]
        rows.remove(next(r for r in rows if r["target"] == "MPV" and r["status"] == "designed"))
        self.invalid("unexpected combination")

    def test_missing_requirements(self):
        self.groups["site"]["requirements"].append("T999")
        self.invalid("Unknown requirement")

    def test_duplicate_scope(self):
        rows = self.groups["player"]["entries"]
        rows.append(dict(rows[0]))
        self.invalid("unexpected combination")

    def test_cannot_promote_unchecked_site(self):
        self.groups["site"]["entries"][0]["status"] = "verified-target"
        self.invalid("Missing or reused proof")

    def test_move_linux_proof_to_windows(self):
        rows = [r for r in self.groups["player"]["entries"] if r["target"] == "MPV"]
        rows[0]["scope"], rows[1]["scope"] = rows[1]["scope"], rows[0]["scope"]
        self.invalid("Wrong proof")

    def test_cannot_promote_fixture_by_editing_both_statuses(self):
        self.data["proofs"]["connect-html5"]["status"] = "verified-target"
        row = next(row for row in self.groups["extension"]["entries"] if row["target"] == "Chromium")
        row["status"] = "verified-target"
        self.invalid("Unreviewed qualification")

    def test_bad_proof_path(self):
        self.data["proofs"]["linux-mpv"]["checks"][0]["path"] = "../outside"
        self.invalid("Missing proof reference")

    def test_missing_test_function(self):
        self.data["proofs"]["simkl-bridge"]["checks"][-1]["contains"] = "fn removed_test()"
        self.invalid("Missing proof reference")

    def test_all_mpv_receipts_are_required(self):
        self.data["proofs"]["linux-mpv"]["receipts"].pop()
        self.invalid("All five")

    def test_unrelated_binary(self):
        self.data["proofs"]["linux-mpv"]["artifact_sha256"] = "a" * 64
        self.invalid("Different workload")

    def test_modified_measurement(self):
        reader = registry.read
        path = registry.MPV_RECEIPTS[2]
        record = json.loads(reader(path))
        record["receipt"]["frames"][0]["resident_bytes"] = 7
        with mock.patch.object(registry, "read", side_effect=lambda p: json.dumps(record)
                               if p == path else reader(p)):
            self.invalid("Changed trial")

    def test_relabel_both_linux_qualifications(self):
        proof = self.data["proofs"]["linux-mpv"]
        row = next(r for r in self.groups["player"]["entries"] if r.get("proof") == "linux-mpv")
        proof["scope"] = row["scope"] = "Windows 11 real account"
        self.invalid("Linux mpv evidence")

    def test_changed_claim(self):
        self.data["proofs"]["linux-mpv"]["observed"] = "Complete in three seconds"
        self.invalid("checkpoint range differs")

    def test_missing_test_path(self):
        self.data["proofs"]["connect-html5"]["checks"].pop()
        self.invalid("Missing proof reference")

    def test_private_field_would_be_published(self):
        self.groups["account"]["entries"][0]["local_only_annotation"] = "synthetic"
        self.invalid("Unexpected fields")

    def test_repeated_json_field(self):
        with self.assertRaisesRegex(ValueError, "Duplicate JSON field"):
            json.loads('{"status":"designed","status":"verified-target"}',
                       object_pairs_hook=registry.unique_fields)

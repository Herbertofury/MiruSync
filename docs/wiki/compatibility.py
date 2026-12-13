"""Validate the machine-readable compatibility register against the brief and proof files."""
from collections import Counter
from datetime import date
from hashlib import sha256
from html import escape
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
REGISTRY = ROOT / "project/COMPATIBILITY.json"
GUIDE = ROOT / "wiki/Compatibility.md"
LEVELS = {"designed", "fixture-tested", "verified-target"}
# Reviewed test kinds: the same source library does not certify multiple platforms.
EVIDENCE = {
    "linux-mpv": ("Linux mpv", "player", "MPV", "verified-target"),
    "windows-sessions": ("Windows sessions", "session", "GSMTC", "fixture-tested"),
    "simkl-bridge": ("SIMKL bridge", "account", "SIMKL", "fixture-tested"),
    "connect-html5": ("Connect HTML5", "extension", "Chromium", "fixture-tested"),
}
# Broad, open-ended research categories are not names of supported products.
OPEN_ENDED = {
    "Additional relevant players discovered during research",
    "Other relevant media-tracking services",
    "Other popular anime streaming websites",
    "Relevant websites supported by MAL-Sync",
    "Additional regional streaming platforms discovered during research",
}
BRIEF_SECTIONS = {
    "player": "Initial required targets:",
    "account": "### Integrated website targets",
    "provider-web": "### Integrated website targets",
    "site": "### Initial streaming platform targets",
}
# A new runtime qualification needs a reviewed verifier for its exact evidence format.
MPV_RECEIPTS = tuple(f"scripts/profile/evidence/mpv-{n}.json" for n in range(1, 6))
PROOF_FILES = {
    "linux-mpv": {"crates/miru-detection/src/mpv.rs", "scripts/profile/README.md"},
    "windows-sessions": {"project/STATUS.md", "crates/miru-detection/src/session.rs",
                         "crates/miru-detection/src/lib.rs"},
    "simkl-bridge": {"project/STATUS.md", "crates/miru-bridge/src/auth/tests/tls.rs",
                     "crates/miru-bridge/src/queue/tests.rs"},
    "connect-html5": {"project/STATUS.md", "extensions/mirusync-connect/tests/browser.py"},
}


def unique_fields(pairs):
    fields = dict(pairs)
    check(len(fields) == len(pairs), "Duplicate JSON field")
    return fields


def check(ok, message):
    if not ok:
        raise ValueError(message)


def read(path):
    file = ROOT / path
    check(file.resolve().is_relative_to(ROOT) and not file.is_symlink(),
          f"Expected repository evidence: {path}")
    return file.read_text(encoding="utf-8")


def nonempty(value):
    return isinstance(value, str) and value.strip() and not any(ord(c) < 32 for c in value)


def expected_targets(brief):
    expected = {}
    for group, heading in BRIEF_SECTIONS.items():
        parts = brief.split(heading + "\n\n")
        check(len(parts) == 2, f"Review updated scope heading: {heading}")
        values = parts[1].split("\n\n", 1)[0].splitlines()
        check(values and all(line.startswith("- ") for line in values), f"Missing {heading}")
        expected[group] = {item[2:].strip() for item in values} - OPEN_ENDED
    expected["session"] = {"GSMTC", "MPRIS", "macOS media sessions"}
    expected["extension"] = {"Chromium", "Opera GX", "Firefox"}
    return expected


def verify_mpv(proof):
    check(proof["group"] == "player" and proof["target"] == "MPV",
          "No runtime receipt verifier for this target")
    check(proof.get("receipts") == list(MPV_RECEIPTS), "All five mpv trials are required")
    check(re.fullmatch(r"[a-f0-9]{40}", proof.get("source_revision", "")),
          "Missing source revision")
    check(proof["source_revision"] in read("scripts/profile/README.md"),
          "Unmatched detector revision")
    check(proof["scope"].startswith("Linux x86-64, mpv 0.40.0, "),
          "Linux mpv evidence does not qualify a different target")
    hashes = set()
    watched = []
    for i, path in enumerate(MPV_RECEIPTS, 1):
        trial = json.loads(read(path))
        capture = trial["receipt"]
        check(trial["trial"] == i and trial["passed"] is True, f"Failed trial {path}")
        raw = (json.dumps(capture, indent=2) + "\n").encode()
        check(sha256(raw).hexdigest() == trial["original_json_sha256"], f"Changed trial {path}")
        hashes.add(trial["original_json_sha256"])
        watched.append(trial["first_watched_ms"])
        check(capture["declared_artifact_sha256"] == proof["artifact_sha256"]
              and capture["os"] == "Linux" and capture["architecture"] == "x86_64"
              and capture["scenario"] == "fixture" and capture["continuous_cpu_samples"]
              and len(capture["frames"]) == 13, f"Different workload: {path}")
        check(8000 <= trial["first_watched_ms"] <= trial["end_viewed_ms"] < 16000,
              f"Invalid coverage boundary: {path}")
    check(len(hashes) == len(MPV_RECEIPTS), "Repeated mpv trial")
    observed = f"{min(watched)/1000:.3f} to {max(watched)/1000:.3f} seconds"
    check(observed in proof["observed"], "mpv checkpoint range differs from evidence")


def validate(data, brief):
    check(set(data) == {"schema", "date", "scope", "ledger", "levels", "groups", "proofs"},
          "Unexpected registry fields")
    check(data["schema"] == "mirusync.compatibility.v1" and set(data["levels"]) == LEVELS,
          "Wrong registry version or status vocabulary")
    check(all(nonempty(text) for text in data["levels"].values()), "Missing status definition")
    check(data["scope"] == "project/BRIEF.md" and data["ledger"] == "project/STATUS.md",
          "Use the canonical brief and ledger")
    check(date.fromisoformat(data["date"]).isoformat() == data["date"], "Expected ISO date")
    expected = expected_targets(brief)
    ids = set(re.findall(r"^- \[[ xX]\] (T\d{3}):", brief, flags=re.M))
    groups = [group["id"] for group in data["groups"]]
    check(set(groups) == set(expected) and len(groups) == len(expected), "Missing or duplicate group")
    seen, referenced = set(), set()
    counts = Counter()
    for group in data["groups"]:
        kind = group["id"]
        check(set(group) == {"id", "title", "requirements", "entries", "next_gate"},
              f"Unexpected group fields: {kind}")
        check(nonempty(group["title"]) and nonempty(group["next_gate"]),
              f"Missing verification gate for {kind}")
        check(group["requirements"] and set(group["requirements"]) <= ids,
              f"Unknown requirement for {kind}")
        names = {item["target"] for item in group["entries"]}
        check(expected[kind] == names, f"{kind} names differ from brief: {expected[kind] ^ names}")
        counts_by_target = Counter(item["target"] for item in group["entries"])
        planned = Counter(expected[kind])
        if kind == "player":
            planned["MPV"] += 1  # Windows target, plus the separate Linux fixture
        check(counts_by_target == planned, f"Missing or unexpected combination in {kind}")
        for entry in group["entries"]:
            key = (kind, entry["target"], entry["scope"])
            check(nonempty(entry["scope"]) and key not in seen, f"Missing or repeated scope: {key}")
            seen.add(key)
            status = entry["status"]
            check(set(entry) <= {"target", "scope", "status", "proof"}, f"Unexpected fields: {key}")
            check(status in LEVELS, f"Unrecognized status for {key}")
            counts[status] += 1
            if status == "designed":
                check("proof" not in entry, f"Unclassified proof for {key}")
                continue
            label = entry.get("proof")
            check(label in data["proofs"] and label not in referenced, f"Missing or reused proof: {key}")
            referenced.add(label)
            check(label in EVIDENCE and EVIDENCE[label][1:] == (kind, entry["target"], status),
                  f"Unreviewed qualification: {label}")
            proof = data["proofs"][label]
            fields = {"group", "target", "scope", "status", "observed", "limits", "checks"}
            if status == "verified-target":
                fields |= {"receipts", "artifact_sha256", "source_revision"}
            check(set(proof) == fields, f"Unexpected proof fields: {key}")
            check((proof["group"], proof["target"], proof["scope"]) == key
                  and proof["status"] == status, f"Wrong proof for {key}")
            check(nonempty(proof["observed"]) and nonempty(proof["limits"]) and proof["checks"],
                  f"Incomplete evidence for {key}")
            witnesses = [w["path"] for w in proof["checks"]]
            check(Counter(witnesses) == Counter(PROOF_FILES[label]), f"Missing proof reference: {key}")
            for witness in proof["checks"]:
                path = witness["path"]
                check(set(witness) == {"path", "contains"} and nonempty(witness["contains"])
                      and "`" not in witness["contains"]
                      and witness["contains"] in read(path), f"Missing proof reference: {path}")
            if status == "verified-target":
                verify_mpv(proof)
    check(set(data["proofs"]) == referenced == set(EVIDENCE), "Missing or unreferenced proof")
    return counts


def safe(text):
    # Registry values are data, never Markdown commands, links or table delimiters.
    return escape(text).replace("|", "&#124;").replace("[", "&#91;").replace("`", "&#96;")


def render(data):
    validate(data, read("project/BRIEF.md"))
    lines = [
        "# Compatibility by target", "",
        "Check one player, website or account at a time. A Linux test does not certify Windows.",
        "", f"Evidence snapshot: **{data['date']}** · [Verification ledger](../project/STATUS.md) "
            "· [Quick compatibility guide](Support-Matrix.md)", "",
    ]
    for name, meaning in data["levels"].items():
        lines.append(f"- **{name}** · {safe(meaning)}")
    for group in data["groups"]:
        lines += ["", "## " + safe(group["title"]), "", "| Target | Tested scope or goal | Status |",
                  "| --- | --- | --- |"]
        for row in group["entries"]:
            label = row["status"]
            if "proof" in row:
                label = f"[{label}](Compatibility.md#{row['proof']})"
            lines.append(f"| {safe(row['target'])} | {safe(row['scope'])} | {label} |")
        lines += ["", "**Next check:** " + safe(group["next_gate"]), "",
                  "Scope: " + ", ".join(group["requirements"]) + "."]
    for key, proof in data["proofs"].items():
        # Plain headings give the same fragment in GitHub and the static guide.
        lines += ["", "## " + EVIDENCE[key][0], "", f"**{safe(proof['target'])}** · {safe(proof['observed'])}",
                  "", "**Limits:** " + safe(proof["limits"]), ""]
        for witness in proof["checks"]:
            lines.append(f"- `{witness['path']}` · `{witness['contains']}`")
        if key == "linux-mpv":
            lines += ["", "[Review the five measured runs](../scripts/profile/README.md)."]
    lines += ["", "## Source data", "", "Machine-readable source: `project/COMPATIBILITY.json`. "
              "Use the [readiness guide](Readiness.md) "
              "for the wider acceptance criteria."]
    return "\n".join(lines) + "\n"


def sync(check_only=True):
    data = json.loads(read("project/COMPATIBILITY.json"), object_pairs_hook=unique_fields)
    content = render(data)
    if check_only:
        check(GUIDE.read_text(encoding="utf-8") == content, "Regenerate wiki/Compatibility.md")
    else:
        GUIDE.write_bytes(content.encode())
    n = sum(len(g["entries"]) for g in data["groups"])
    print(f"OK: {n} scoped compatibility rows, {len(data['proofs'])} evidence records")


if __name__ == "__main__":
    sync()

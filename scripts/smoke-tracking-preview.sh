#!/usr/bin/env bash
# Offline process smoke for the tracking candidate, not account/runtime proof.
set -euo pipefail
tool="${1:-target/debug/miru-tool}"
bridge="${2:-target/debug/miru-bridge}"
repo="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
db="$work/replay.sqlite"
fixture="$work/rejected.jsonl"

"$tool" add "$db" "Existing synthetic title" >/dev/null
"$tool" list "$db" >"$work/before"
cat >"$fixture" <<'JSONL'
{"source":"fixture","session":"review","title":"Synthetic Replay E01","at_ms":0,"position_ms":0,"duration_ms":10000,"state":"playing"}
{"source":"fixture","session":"review","title":"Synthetic Replay E01","at_ms":1000,"position_ms":15000,"duration_ms":10000,"state":"playing"}
JSONL
rc=0
"$tool" replay "$db" "$fixture" >"$work/replay.out" 2>"$work/replay.err" || rc=$?
test "$rc" = 1
test ! -s "$work/replay.out"
grep -F 'Observation on line 2 was rejected; replay rolled back:' "$work/replay.err" >/dev/null
"$tool" list "$db" >"$work/after"
cmp "$work/before" "$work/after"
printf '%s\n' 'PASS: Rejected second replay row leaves the existing library listing unchanged.'

fixtures="$repo/crates/miru-bridge/fixtures"
cp -- "$fixtures/watchlist-review.json" "$work/watchlist-review.json"
cp -- "$fixtures/watchlist-review.expected.json" "$work/expected.json"
bridge_path="$(dirname -- "$bridge")"
bridge="$(cd -- "$bridge_path" && pwd)/$(basename -- "$bridge")"
(
    cd -- "$work"
    "$bridge" snapshot-preview watchlist-review.json >review.json 2>review.err
    test ! -s review.err
    cmp watchlist-review.json "$fixtures/watchlist-review.json"
    # Workspace features can change JSON key order; CRLF is also valid JSON.
    python - <<'PY'
import json
from pathlib import Path

def normalized(path):
    value = json.loads(Path(path).read_text(encoding="utf-8"))
    return json.dumps(value, sort_keys=True, separators=(",", ":"))

if normalized("expected.json") != normalized("review.json"):
    raise SystemExit("Offline watchlist report differs from the expected JSON values.")
PY
    printf '%s\n' '{"schema":1,"account":42,"batches":[]}' >rejected.json
    rc=0
    "$bridge" snapshot-preview rejected.json >rejected.out 2>rejected.err || rc=$?
    test "$rc" = 1
    test ! -s rejected.out
    grep -F 'at least one batch' rejected.err >/dev/null
)
printf '%s\n' 'PASS: Offline SIMKL fixture matches the expected report; rejected input emits no report.'

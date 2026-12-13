#!/usr/bin/env bash
# Run this against the built MiruSync diagnostics binary; uses only disposable data.
set -euo pipefail
tool="${1:-target/debug/miru-tool}"
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
db="$work/library.sqlite"
fixture="$work/sample.jsonl"
"$tool" threshold "$db" 50
"$tool" add "$db" "A synthetic watchlist item"
cat >"$fixture" <<'JSONL'
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":0,"duration_ms":10000,"at_ms":1797141000000,"state":"playing","rate":1.0}
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":1000,"duration_ms":10000,"at_ms":1797141001000,"state":"playing","rate":1.0}
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":2000,"duration_ms":10000,"at_ms":1797141002000,"state":"playing","rate":1.0}
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":3000,"duration_ms":10000,"at_ms":1797141003000,"state":"playing","rate":1.0}
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":4000,"duration_ms":10000,"at_ms":1797141004000,"state":"playing","rate":1.0}
{"source":"fixture-player","session":"smoke-A","title":"MiruSync fixture film","position_ms":5000,"duration_ms":10000,"at_ms":1797141005000,"state":"playing","rate":1.0}
JSONL
"$tool" replay "$db" "$fixture"
listing="$("$tool" list "$db")"
printf '%s\n' "$listing"
grep -F 'A synthetic watchlist item' <<<"$listing" >/dev/null
grep -F 'MiruSync fixture film' <<<"$listing" >/dev/null
grep -F $'\twatched\t50.00% viewed\t' <<<"$listing" >/dev/null
"$tool" replay "$db" "$fixture" >/dev/null
test "$("$tool" list "$db")" = "$listing"
printf '%s\n' 'PASS: Offline CLI fixture reaches 50% coverage, persists across processes and ignores replay.'

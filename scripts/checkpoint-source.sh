#!/usr/bin/env bash
# Export a complete committed source tree and a recoverable Git history bundle.
set -euo pipefail
if [ "$#" -ne 1 ]; then
  printf '%s\n' 'Usage: bash scripts/checkpoint-source.sh /path/to/new-output-directory' >&2
  exit 2
fi
root="$(git rev-parse --show-toplevel)"
out="$(realpath -m -- "$1")"
if [ -e "$out" ] || [[ "$out/" == "$root/"* ]]; then
  printf '%s\n' 'Choose a new output directory outside the checkout.' >&2
  exit 2
fi
cd "$root"
if [ -n "$(git status --porcelain)" ] || [ "$(git rev-parse --is-shallow-repository)" != "false" ]; then
  printf '%s\n' 'Commit all intended source and use a non-shallow clone before exporting.' >&2
  exit 2
fi
sha="$(git rev-parse HEAD)"
tree="$(git rev-parse 'HEAD^{tree}')"
branch="$(git symbolic-ref --quiet --short HEAD)"
mkdir -p -- "$out"
git archive --format=zip --prefix="MiruSync/" -o "$out/MiruSync-source.zip" "$sha"
git bundle create "$out/MiruSync-history.bundle" "$branch"
git bundle verify "$out/MiruSync-history.bundle"
printf 'source_commit=%s\nsource_tree=%s\nbranch=%s\n' "$sha" "$tree" "$branch" >"$out/SOURCE.txt"
(
  cd "$out"
  sha256sum SOURCE.txt MiruSync-source.zip MiruSync-history.bundle > SHA256SUMS
  sha256sum -c SHA256SUMS
)

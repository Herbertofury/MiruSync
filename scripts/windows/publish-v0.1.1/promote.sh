#!/usr/bin/env bash
# Execute only within the exact GitHub promotion workflow after root verifies Windows CI and hashes.
set -euo pipefail
: "${GITHUB_REPOSITORY:?}" "${GITHUB_REF:?}" "${ARTIFACT_RUN:?}" "${SOURCE_SHA:?}" "${ASSET_SHA_FILE:?}"
[[ "$GITHUB_REPOSITORY" == Herbertofury/MiruSync && "$GITHUB_REF" == refs/heads/release/mirusync-v0.1.1-publish ]]
[[ "$SOURCE_SHA" =~ ^[0-9a-f]{40}$ && "$ARTIFACT_RUN" =~ ^[0-9]+$ ]]
[[ $(git rev-parse HEAD) == "$SOURCE_SHA" ]]
tag=v0.1.1
prefix=MiruSync-0.1.1-Windows-x64
artifact="MiruSync-Windows-Release-0.1.1-$SOURCE_SHA"
stage=$(mktemp -d)
const_files=("$prefix-Setup.exe" "$prefix-Portable.zip" SHA256SUMS windows-install-evidence.json)
# No implicit tag reuse, overwrite or duplicate release.
existing=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=100" --paginate --jq ".[] | select(.tag_name == \"$tag\") | .id")
test -z "$existing"
# Fail for any error other than an explicitly absent exact tag, via the list API.
tag_refs=$(gh api "repos/$GITHUB_REPOSITORY/git/matching-refs/tags/$tag" --jq ".[] | select(.ref == \"refs/tags/$tag\") | .ref")
test -z "$tag_refs"
gh run download "$ARTIFACT_RUN" --repo "$GITHUB_REPOSITORY" --name "$artifact" --dir "$stage"
test "$(find "$stage" -type f | wc -l)" -eq 4
(cd "$stage" && sha256sum --check "$ASSET_SHA_FILE")
pinned_paths=()
for file in "${const_files[@]}"; do test -f "$stage/$file"; pinned_paths+=("$stage/$file"); done
test -f project/RELEASE-NOTES-v0.1.1.md
release_notes="$stage/notes.md"
cat project/RELEASE-NOTES-v0.1.1.md > "$release_notes"
printf '\n## Build verification\n\nWindows x64 install, launch and reopen, and non-destructive uninstall passed on the GitHub-hosted Windows runner. The [exact build workflow](https://github.com/%s/actions/runs/%s) produced these files. This is an unsigned early release; live SIMKL login, embedded site playback and head-to-head resource results are not certified.\n' "$GITHUB_REPOSITORY" "$ARTIFACT_RUN" >> "$release_notes"
gh release create "$tag" "${pinned_paths[@]}" --repo "$GITHUB_REPOSITORY" \
  --title "MiruSync v0.1.1 | Windows x64" --draft --prerelease \
  --target "$SOURCE_SHA" --notes-file "$release_notes"
id=$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=100" --paginate --jq ".[] | select(.tag_name == \"$tag\" and .draft == true and .prerelease == true and .target_commitish == \"$SOURCE_SHA\") | .id")
[[ "$id" =~ ^[0-9]+$ ]]
assets=$(gh api "repos/$GITHUB_REPOSITORY/releases/$id/assets?per_page=30")
test "$(jq '. | length' <<<"$assets")" -eq 4
for file in "${const_files[@]}"; do
  expected_digest=$(sha256sum "$stage/$file" | cut -d ' ' -f 1)
  expected_size=$(stat -c '%s' "$stage/$file")
  jq -e --arg file "$file" --arg hash "sha256:$expected_digest" --argjson size "$expected_size" \
    '[.[] | select(.name == $file and .digest == $hash and .size == $size and .state == "uploaded")] | length == 1' <<<"$assets" >/dev/null
done
gh release edit "$tag" --repo "$GITHUB_REPOSITORY" --draft=false --prerelease
gh api "repos/$GITHUB_REPOSITORY/git/ref/tags/$tag" --jq ".object.sha" | grep -Fx "$SOURCE_SHA"
gh api "repos/$GITHUB_REPOSITORY/releases/tags/$tag" --jq ".html_url"

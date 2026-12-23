#!/usr/bin/env bash
# Makes the table of what the casks of Homebrew tell of apps
# (src-tauri/casks/generate.ts), which fails when too little is in it. For a
# pull request that moves it to other commits of Homebrew, it prints which
# folders are in it now and were not, which is what to read before the pull
# request is merged: Hako moves those to the Trash.
set -euo pipefail

cd "$(dirname "$0")/../.."
bun run casks

[[ -n "${GITHUB_BASE_REF:-}" ]] || exit 0
git fetch --quiet --depth=1 origin "$GITHUB_BASE_REF"
file=src-tauri/casks/commits.txt
before="$(mktemp)"
if git show "FETCH_HEAD:$file" >"$before" 2>/dev/null && ! cmp -s "$before" "$file"; then
  bun src-tauri/casks/generate.ts --compare "$before"
fi

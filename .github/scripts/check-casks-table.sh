#!/usr/bin/env bash
# Checks that the table of the casks in the repository is the one that
# src-tauri/casks/generate.ts makes of the commits in commits.txt, by making it
# anew. That fetches files from GitHub, which does not always answer, so only a
# pull request that changes something in src-tauri/casks does it.
set -euo pipefail

cd "$(dirname "$0")/../.."
folder=src-tauri/casks

if [[ -z "${GITHUB_BASE_REF:-}" ]]; then
  echo "ok: the table of the casks was checked in the pull request that changed it"
  exit 0
fi
git fetch --quiet --depth=1 origin "$GITHUB_BASE_REF"
if git diff --quiet FETCH_HEAD HEAD -- "$folder"; then
  echo "ok: this pull request does not change $folder"
  exit 0
fi

bun run casks
changed="$(git status --porcelain -- "$folder")"
if [[ -n "$changed" ]]; then
  echo "FAILED: the table in $folder is not the one of its commits.txt and scripts. Run \"bun run casks\" and commit what it changes:" >&2
  echo "$changed" >&2
  exit 1
fi
echo "ok: the table in $folder is the one of its commits.txt and scripts"

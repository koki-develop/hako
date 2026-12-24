#!/usr/bin/env bash
# Checks that the table of the casks in the repository is the one that
# src-tauri/casks/generate.ts makes of the commits in commits.txt, by making it
# anew. That fetches files from GitHub, which does not always answer, so it is
# done only when the last commit changes something in src-tauri/casks. For a pull
# request, that is the merge commit CI checks out, and so all of it.
set -euo pipefail

cd "$(dirname "$0")/../.."
folder=src-tauri/casks

if git diff --quiet HEAD^ HEAD -- "$folder"; then
  echo "ok: $folder is as it was"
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

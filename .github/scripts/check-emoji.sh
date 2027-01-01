#!/usr/bin/env bash
# Checks that the emoji in the repository are those that src-tauri/emoji/generate.ts makes
# of the packages beside it, by making them anew. That downloads about 250 MB, so it is done
# only when the last commit changes something in src-tauri/emoji. For a pull request, that is
# the merge commit CI checks out, and so all of it.
set -euo pipefail

cd "$(dirname "$0")/../.."
folder=src-tauri/emoji

if git diff --quiet HEAD^ HEAD -- "$folder"; then
  echo "ok: $folder is as it was"
  exit 0
fi

bun run emoji
changed="$(git status --porcelain -- "$folder")"
if [[ -n "$changed" ]]; then
  echo "FAILED: the emoji in $folder are not those of its packages and scripts. Run \"bun run emoji\" and commit what it changes:" >&2
  echo "$changed" >&2
  exit 1
fi
echo "ok: the emoji in $folder are those of its packages and scripts"

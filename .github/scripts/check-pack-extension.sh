#!/usr/bin/env bash
# Checks that pack-extension.sh makes a file with the folder of the extension
# alone and all that is in it, and that its script still runs: a release makes
# the file only after the app is built and signed.
#
# usage: check-pack-extension.sh
set -euo pipefail

cd "$(dirname "$0")/../.."
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

.github/scripts/pack-extension.sh npm "$workdir/npm.hakoext"
unzip -q "$workdir/npm.hakoext" -d "$workdir/unpacked"
[[ "$(ls -A "$workdir/unpacked")" == npm ]] || {
  echo "FAILED: the file has $(ls -A "$workdir/unpacked"), not npm alone" >&2
  exit 1
}
mkdir "$workdir/npm"
git archive HEAD:extensions/npm | tar -x -C "$workdir/npm"
diff -r "$workdir/npm" "$workdir/unpacked/npm"
run="$(jq -r .run "$workdir/unpacked/npm/extension.json")"
[[ -x "$workdir/unpacked/npm/$run" ]] || {
  echo "FAILED: $run cannot be run once it is unpacked" >&2
  exit 1
}
echo "ok: the file has all of npm, and $run can be run"

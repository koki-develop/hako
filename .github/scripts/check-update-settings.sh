#!/usr/bin/env bash
# Checks where and how the app looks for updates, in tauri.conf.json: a release
# with a mistake there could never be updated from inside the app again.
#
# usage: check-update-settings.sh
set -euo pipefail

settings="$(jq .plugins.updater "$(dirname "$0")/../../src-tauri/tauri.conf.json")"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

endpoints="$(jq -r '.endpoints[]' <<<"$settings")"
[[ "$endpoints" == "https://github.com/$GITHUB_REPOSITORY/releases/latest/download/latest.json" ]] ||
  fail "the app looks for updates at $endpoints, not in the releases of $GITHUB_REPOSITORY"
[[ "$(jq .requireSignedVersion <<<"$settings")" == true ]] ||
  fail "the app takes an update that does not say which version it is signed for"
dangerous="$(jq -r 'keys[] | select(startswith("dangerous"))' <<<"$settings")"
[[ -z "$dangerous" ]] || fail "the app has $dangerous set"
key="$(jq -r .pubkey <<<"$settings" | base64 --decode)"
[[ "$key" == *$'\n'RW* ]] ||
  fail "the app has no public key to check updates with"
echo "ok: the app looks for updates in the releases of $GITHUB_REPOSITORY, and has a key to check them with"

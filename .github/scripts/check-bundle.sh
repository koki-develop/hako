#!/usr/bin/env bash
# Checks what the app in the disk image holds: that it hides its Dock icon,
# says it is in Japanese, and comes with the licenses of its libraries.
#
# usage: check-bundle.sh <path to the .dmg>
set -euo pipefail

dmg="$1"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
mountpoint="$(mktemp -d)/mount"
mkdir -p "$mountpoint"
trap 'hdiutil detach "$mountpoint" >/dev/null 2>&1 || true' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

hdiutil attach -nobrowse -readonly -mountpoint "$mountpoint" "$dmg"
app="$mountpoint/Hako.app"
plist="$app/Contents/Info.plist"

[[ "$(plutil -extract LSUIElement raw "$plist")" == "true" ]] || fail "the app is not marked as having no Dock icon"
echo "ok: the app is marked as having no Dock icon"
grep -q '"ja"' <<<"$(plutil -extract CFBundleLocalizations json -o - "$plist")" ||
  fail "the app does not say it is in Japanese, so apps would show their English names"
echo "ok: the app says it is in Japanese"

# The licenses of the libraries Hako is built with come with the app.
"$repo/.github/scripts/check-licenses.sh" "$app/Contents/Resources/licenses"

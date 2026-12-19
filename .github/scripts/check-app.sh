#!/usr/bin/env bash
# Checks the built app on a macOS runner: what it holds, then how it behaves
# when started and driven the way a person would, by the Swift tests in checks/.
#
# usage: check-app.sh <path to the .dmg>
#
# A check that fails leaves what the screen and Hako looked like in
# $RUNNER_TEMP/check-evidence (or a temporary folder away from CI), which CI
# keeps.
set -euo pipefail

dmg="$1"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
evidence="${RUNNER_TEMP:-$workdir}/check-evidence"
mkdir -p "$mountpoint" "$evidence"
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

# The checks are compiled with optimizations: the recording of the screen
# measures every frame as it comes. swift test prints what the checks say only
# when it ends, so they also write it to progress.txt as they go, which is kept
# when a check fails or the step runs out of time.
#
# The checks of the icon style change System Settings, so they run apart,
# after the others: a check of another suite never sees the Mac in their look.
HAKO_APP="$app" HAKO_CHECKS_PROGRESS="$evidence/progress.txt" swift test --package-path "$repo/checks" -c release --no-parallel --attachments-path "$evidence" --skip IconStyle
HAKO_APP="$app" HAKO_CHECKS_PROGRESS="$evidence/progress.txt" swift test --package-path "$repo/checks" -c release --no-parallel --attachments-path "$evidence" --filter IconStyle

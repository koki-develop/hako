#!/usr/bin/env bash
# Checks what the app in the disk image holds: that it hides its Dock icon,
# says it is in Japanese and what it controls the Finder for, has its icon,
# needs nothing that macOS does not come with, and comes with the licenses of
# its libraries.
#
# usage: check-bundle.sh <path to the .dmg>
set -euo pipefail

dmg="$1"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
mountpoint="$(mktemp -d)/mount"
mkdir -p "$mountpoint"
trap 'diskutil eject "$mountpoint" >/dev/null 2>&1 || true' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

diskutil image attach --readOnly --nobrowse --mountPoint "$mountpoint" "$dmg"
app="$mountpoint/Hako.app"
plist="$app/Contents/Info.plist"

[[ "$(plutil -extract LSUIElement raw "$plist")" == "true" ]] || fail "the app is not marked as having no Dock icon"
echo "ok: the app is marked as having no Dock icon"
grep -q '"ja"' <<<"$(plutil -extract CFBundleLocalizations json -o - "$plist")" ||
  fail "the app does not say it is in Japanese, so apps would show their English names"
echo "ok: the app says it is in Japanese"
# Without it macOS neither asks the user nor lets Hako have the Finder move an app
# to the Trash, and says so to nobody.
[[ -n "$(plutil -extract NSAppleEventsUsageDescription raw "$plist" 2>/dev/null)" ]] ||
  fail "the app does not say what it controls the Finder for"
echo "ok: the app says what it controls the Finder for"

# Tauri only logs it when it cannot make Assets.car, which macOS 26 and later
# draw the icon from, light, dark and tinted.
assets="$app/Contents/Resources/Assets.car"
[[ -f "$assets" ]] || fail "the app has no Assets.car, so macOS cannot draw its icon in dark or tinted"
icon_name="$(plutil -extract CFBundleIconName raw "$plist")" || fail "the app does not name the icon in its Assets.car"
looks="$(assetutil --info "$assets" |
  jq -r --arg name "$icon_name" '.[] | select(.AssetType == "IconImageStack" and .Name == $name) | .Appearance')"
for look in NSAppearanceNameAqua NSAppearanceNameDarkAqua ISAppearanceTintable; do
  grep -qx "$look" <<<"$looks" || fail "Assets.car has no icon named $icon_name for $look"
done
echo "ok: the app has its icon for macOS 26 and later"
# macOS 15 and earlier, the dialogs of an update and the disk image show this one.
icns="$(plutil -extract CFBundleIconFile raw "$plist")"
[[ "$icns" == "icon.icns" ]] || fail "the icon for macOS 15 and earlier is $icns, not icon.icns"
cmp "$repo/src-tauri/icons/icon.icns" "$app/Contents/Resources/icon.icns" || fail "icon.icns in the app is not the one in the repository"
echo "ok: the app has its icon for macOS 15 and earlier"

# SQLCipher takes its ciphers from the OpenSSL of Homebrew, which a runner has
# and most Macs do not, when a variable of its build says where that is.
libraries="$(otool -L "$app/Contents/MacOS/hako" | tail -n +2)"
if grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)' <<<"$libraries"; then
  fail "the app needs these libraries, which macOS does not come with"
fi
echo "ok: the app needs no library that macOS does not come with"

# What Homebrew's casks tell of the folders of apps, with their license.
for name in casks.json LICENSE; do
  [[ -s "$app/Contents/Resources/casks/$name" ]] || fail "the app comes without casks/$name"
done
echo "ok: the app comes with what the casks tell"

# The licenses of the libraries Hako is built with come with the app.
"$repo/.github/scripts/check-licenses.sh" "$app/Contents/Resources/licenses"

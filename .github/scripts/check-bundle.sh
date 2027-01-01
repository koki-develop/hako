#!/usr/bin/env bash
# Checks what the app in the disk image holds: that it hides its Dock icon,
# says it is in Japanese and what it controls the Finder for, opens the files
# of extensions, has its icon, needs nothing that macOS does not come with, and
# comes with the licenses of its libraries, and with Hako Bots, which starts.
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

# macOS 26 and later draw the icon of an app from its Assets.car, light, dark
# and tinted.
check_icon() { # <app>
  local assets="$1/Contents/Resources/Assets.car" name looks look
  [[ -f "$assets" ]] || fail "$(basename "$1") has no Assets.car, so macOS cannot draw its icon in dark or tinted"
  name="$(plutil -extract CFBundleIconName raw "$1/Contents/Info.plist")" ||
    fail "$(basename "$1") does not name the icon in its Assets.car"
  looks="$(assetutil --info "$assets" |
    jq -r --arg name "$name" '.[] | select(.AssetType == "IconImageStack" and .Name == $name) | .Appearance')"
  for look in NSAppearanceNameAqua NSAppearanceNameDarkAqua ISAppearanceTintable; do
    grep -qx "$look" <<<"$looks" || fail "Assets.car of $(basename "$1") has no icon named $name for $look"
  done
  echo "ok: $(basename "$1") has its icon for macOS 26 and later"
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

# Without it nothing happens when the user opens the file of an extension.
[[ "$(plutil -extract CFBundleDocumentTypes.0.LSItemContentTypes.0 raw "$plist")" == \
  "$(plutil -extract UTExportedTypeDeclarations.0.UTTypeIdentifier raw "$plist")" ]] ||
  fail "the app does not open the files of extensions"
echo "ok: the app opens the files of extensions"

# Tauri only logs it when it cannot make Assets.car.
check_icon "$app"
# macOS 15 and earlier, the dialogs of an update and the disk image show this one.
icns="$(plutil -extract CFBundleIconFile raw "$plist")"
[[ "$icns" == "icon.icns" ]] || fail "the icon for macOS 15 and earlier is $icns, not icon.icns"
cmp "$repo/src-tauri/icons/icon.icns" "$app/Contents/Resources/icon.icns" || fail "icon.icns in the app is not the one in the repository"
echo "ok: the app has its icon for macOS 15 and earlier"

# SQLCipher takes its ciphers from the OpenSSL of Homebrew, which a runner has
# and most Macs do not, when a variable of its build says where that is.
bot="$app/Contents/Helpers/Hako Bots.app"
for executable in "$app/Contents/MacOS/hako" "$bot/Contents/MacOS/hako-bots"; do
  libraries="$(otool -L "$executable" | tail -n +2)"
  if grep -vE '^[[:space:]]+(/usr/lib/|/System/Library/)' <<<"$libraries"; then
    fail "$(basename "$executable") needs these libraries, which macOS does not come with"
  fi
done
echo "ok: the app needs no library that macOS does not come with"

# Hako Bots, which has no Dock icon either and is of the same version, so that
# the copy of it that runs is made again with each version.
bot_plist="$bot/Contents/Info.plist"
plutil -lint "$bot_plist" >/dev/null || fail "macOS cannot read the Info.plist of Hako Bots"
[[ "$(plutil -extract LSUIElement raw "$bot_plist")" == "true" ]] || fail "Hako Bots is not marked as having no Dock icon"
for key in CFBundleShortVersionString LSMinimumSystemVersion; do
  bot_value="$(plutil -extract "$key" raw "$bot_plist")"
  value="$(plutil -extract "$key" raw "$plist")"
  [[ "$bot_value" == "$value" ]] || fail "$key of Hako Bots is $bot_value, not $value"
done
check_icon "$bot"
bot_icon="$bot/Contents/Resources/$(plutil -extract CFBundleIconFile raw "$bot_plist").icns"
[[ -s "$bot_icon" ]] || fail "Hako Bots has no icon for macOS 15 and earlier"
! cmp -s "$repo/src-tauri/icons/icon.icns" "$bot_icon" || fail "Hako Bots has the icon of Hako"
echo "ok: the app comes with Hako Bots"

# As Hako starts it (src-tauri/runner/src/app.rs): the one inside becomes the
# copy, which ends well once its input is closed. The one inside does no work
# itself, as macOS takes it for Hako.
copy="$(dirname "$mountpoint")/Hako Bots.app"
cp -R "$bot" "$copy"
status=0
"$bot/Contents/MacOS/hako-bots" "$copy/Contents/MacOS/hako-bots" </dev/null || status=$?
((status == 0)) || fail "Hako Bots does not start: it ended with $status (Why in src-tauri/runner/src/app.rs)"
status=0
"$bot/Contents/MacOS/hako-bots" </dev/null || status=$?
((status == 14)) || fail "Hako Bots is to do no work inside Hako, which it says with 14, not $status"
echo "ok: Hako Bots starts from its copy, and not inside the app"

# What Homebrew's casks tell of the folders of apps, with their license.
for name in casks.json LICENSE; do
  [[ -s "$app/Contents/Resources/casks/$name" ]] || fail "the app comes without casks/$name"
done
echo "ok: the app comes with what the casks tell"

# The emoji with their names, and the license of each of what they are made of.
[[ -s "$app/Contents/Resources/emoji/emoji.json" ]] || fail "the app comes without emoji/emoji.json"
for holder in "Unicode, Inc." "Miles Johnson" "Nara Institute of Science"; do
  grep -qF "$holder" "$app/Contents/Resources/emoji/LICENSE" ||
    fail "the app comes without the license of the emoji by $holder"
done
echo "ok: the app comes with the emoji"

# The licenses of the libraries Hako is built with come with the app.
"$repo/.github/scripts/check-licenses.sh" "$app/Contents/Resources/licenses"

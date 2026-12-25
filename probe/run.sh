#!/usr/bin/env bash
# A probe, not for merge: the icon of Hako Bots, as macOS draws it, where it asks
# for a permission and lists it, and whether the one before it stays after an update.
set -uo pipefail
cd "$(dirname "$0")" || exit
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1
sw_vers; xcodebuild -version
w="$(mktemp -d)"; out="$w/out"; mkdir -p "$out"
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
part() { echo "--- $* ($(date +%T))"; }
icon=../src-tauri/icons/HakoBots.icon

part "drawn by Icon Composer"
tool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
for look in Default Dark ClearLight ClearDark TintedLight TintedDark; do
  at_most 30 "$tool" "$icon" --export-image --output-file "$out/$look.png" --platform macOS --rendition "$look" --width 256 --height 256 --scale 1 2>&1 | tail -1
done
at_most 30 "$tool" "$icon" --export-image --output-file "$out/Default-32.png" --platform macOS --rendition Default --width 32 --height 32 --scale 1 2>&1 | tail -1

part "made as bots/make.sh does"
mkdir "$w/made"
at_most 90 actool "$icon" --app-icon HakoBots --compile "$w/made" --platform macosx --target-device mac \
  --minimum-deployment-target 13.0 --output-partial-info-plist "$w/icon.plist" --output-format human-readable-text --notices --warnings
ls -l "$w/made"; cat "$w/icon.plist"
assetutil --info "$w/made/Assets.car" | jq -c '.[] | [.AssetType, .Name, .Appearance, .PixelWidth]'
iconutil -c iconset "$w/made/HakoBots.icns" -o "$w/made.iconset" && ls -l "$w/made.iconset"
cp "$w/made.iconset/icon_128x128@2x.png" "$out/icns-256.png"; cp "$w/made.iconset/icon_16x16.png" "$out/icns-16.png"

for f in "$out"/*.png; do echo "PNG $(sw_vers -productVersion)-2-$(basename "$f" .png) $(base64 -i "$f" | tr -d '\n')"; done

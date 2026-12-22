#!/usr/bin/env bash
# A probe, not for merge (DEV-344).
set -uo pipefail
sw_vers
system_profiler SPDisplaysDataType | grep -i resolution
defaults write com.apple.universalaccess reduceTransparency -bool false
out="$RUNNER_TEMP/shots"
mkdir -p "$out"
swiftc -swift-version 5 -O probe/pages.swift -o "$RUNNER_TEMP/pages" || exit 1
picture=$(find /System/Library/Desktop\ Pictures -maxdepth 1 -name "*.heic" | head -1)
echo "error picture: $picture"
osascript -e "tell application \"System Events\" to tell every desktop to set picture to \"$picture\""
for mode in light dark; do
  dark=false
  [ "$mode" = dark ] && dark=true
  osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $dark"
  sleep 3
  "$RUNNER_TEMP/pages" probe/pages "$out" "$mode" -AppleLanguages '(ja)' -AppleLocale ja_JP
done
for f in "$out"/*.png; do
  sips -s format jpeg -s formatOptions 85 "$f" --out "${f%.png}.jpg" >/dev/null
  echo "SHOT $(basename "${f%.png}") $(base64 -i "${f%.png}.jpg" | tr -d '\n')"
done

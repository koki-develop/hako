#!/usr/bin/env bash
# A probe, not for merge (DEV-344).
set -uo pipefail
sw_vers
system_profiler SPDisplaysDataType | grep -i resolution
defaults write com.apple.universalaccess reduceTransparency -bool false
out="$RUNNER_TEMP/shots"
mkdir -p "$out"
swiftc -swift-version 5 -O probe/native.swift -o "$RUNNER_TEMP/native" || exit 1
for mode in light dark; do
  dark=false
  [ "$mode" = dark ] && dark=true
  osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $dark"
  sleep 3
  for kind in grouped classic side tabs; do
    "$RUNNER_TEMP/native" "$kind" "$out/$mode-$kind.png" -AppleLanguages '(ja)' -AppleLocale ja_JP
  done
  open "x-apple.systempreferences:com.apple.LoginItems-Settings.extension"
  sleep 8
  screencapture -x "$out/$mode-system-settings.png"
  osascript -e 'quit app "System Settings"'
  sleep 2
done
for f in "$out"/*.png; do
  sips -s format jpeg -s formatOptions 85 "$f" --out "${f%.png}.jpg" >/dev/null
  echo "SHOT $(basename "${f%.png}") $(base64 -i "${f%.png}.jpg" | tr -d '\n')"
done

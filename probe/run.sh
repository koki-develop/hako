#!/usr/bin/env bash
# A probe, not for merge: whether macOS asks about the clipboard after a paste in a page.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=360 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"
w=$(mktemp -d)

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
# Puts a small picture of the screen in the log, as base64.
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 640 -s formatOptions 30 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
# Runs the app as one macOS has never seen, which asks when `asks` is yes.
try() {
  local mode=$1 asks=$2 id app
  id="koki.probe.$mode.$asks.$RANDOM"
  app="/Applications/Probe-$mode-$asks.app"
  part "$mode, asks: $asks"
  mkdir -p "$app/Contents/MacOS"
  cp "$p" "$app/Contents/MacOS/prog"
  cat >"$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$id</string>
<key>CFBundleExecutable</key><string>prog</string>
<key>CFBundleName</key><string>Probe $mode</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
  codesign -s - --force "$app" 2>&1 | grep -v replacing
  [[ $asks == yes ]] && defaults write "$id" EnablePasteboardPrivacyDeveloperPreview -bool yes
  at_most 10 "$p" copy "$w/a.txt" "$w/b.png"
  at_most 10 open -n "$app" --args "$mode" "$w/$mode-$asks.log"
  sleep 3
  at_most 5 "$p" windows
  [[ $mode == timer ]] || at_most 5 "$p" key paste
  sleep 3
  cat "$w/$mode-$asks.log"
  at_most 5 "$p" windows
  shot "$mode-$asks"
  pkill -9 -f "$app"
  at_most 5 "$p" key escape
  sleep 1
}

# The most wanted first, what may hang last.
measure() {
  touch "$w/a.txt" "$w/b.png"
  try page yes
  try menu yes
  try late yes
  try timer yes
  try page no
  try timer no
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x prog
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

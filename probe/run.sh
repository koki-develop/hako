#!/usr/bin/env bash
# A probe, not for merge: whether macOS asks about the clipboard after a paste in a page.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=420 # seconds for all of it, less than timeout-minutes in probe.yml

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
# What the main thread waits for.
where() {
  local pid
  pid=$(pgrep -f "$2/Contents/MacOS/prog" | head -1)
  # The first branch of the tree, which is the heaviest.
  at_most 20 sample "$pid" 1 -mayDie 2>/dev/null | awk '
    /com.apple.main-thread/ { on = 1; last = 0; next }
    on && match($0, /[0-9]+ [^ ]/) {
      if (RSTART <= last) exit
      last = RSTART
      name = substr($0, RSTART)
      sub(/^[0-9]+ /, "", name); sub(/  \(in.*/, "", name)
      print "    at " substr(name, 1, 110)
    }' | tail -45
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
  sleep 6
  at_most 5 "$p" windows
  where "$mode-$asks" "$app"
  [[ $mode == timer ]] || at_most 5 "$p" key paste
  for turn in 1 2 3; do
    sleep 4
    echo "after $turn: $(at_most 5 "$p" windows)"
    where "$mode-$asks" "$app"
    shot "$mode-$asks-$turn"
    # It allows what is asked, and is nothing to the page.
    [[ $asks == yes ]] && at_most 5 "$p" key return
    [[ $asks == warm ]] && break
  done
  cat "$w/$mode-$asks.log"
  pkill -9 -f "$app"
  at_most 5 "$p" key escape
  sleep 1
}

# The most wanted first, what may hang last.
measure() {
  touch "$w/a.txt" "$w/b.png"
  try page warm
  try page yes
  try menu yes
  try timer yes
  try page no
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

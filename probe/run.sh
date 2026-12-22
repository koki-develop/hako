#!/usr/bin/env bash
# A probe, not for merge (DEV-344).
set -uo pipefail
sw_vers
app="$RUNNER_TEMP/Probe.app"
mkdir -p "$app/Contents/MacOS"
swiftc -swift-version 5 -O probe/space.swift -o "$app/Contents/MacOS/Probe" || exit 1
cat >"$app/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.probe.space</string>
<key>CFBundleExecutable</key><string>Probe</string>
<key>CFBundleName</key><string>Probe</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
codesign --force --sign - "$app"
log="$RUNNER_TEMP/probe.log"
: >"$log"
printf 'x' >"$RUNNER_TEMP/a.txt"
open -a TextEdit "$RUNNER_TEMP/a.txt"
sleep 4
full() {
  osascript -e "tell application \"System Events\" to tell process \"TextEdit\" to set value of attribute \"AXFullScreen\" of window 1 to $1"
  sleep 4
}
round() {
  for v in A B C D E F G H I; do
    osascript -e 'tell application "TextEdit" to activate'
    sleep 3
    echo "[$v$1] --- before: $(osascript -e 'tell application "System Events" to get name of first process whose frontmost is true')" >>"$log"
    open -n "$app" --args "$v$1" "$log"
    sleep 14
    pkill -x Probe
    sleep 1
  done
}
full true
round -full
full false
for v in A B; do
  osascript -e 'tell application "TextEdit" to activate'
  sleep 2
  open -n "$app" --args "$v-desk" "$log"
  sleep 14
  pkill -x Probe
done
cat "$log"

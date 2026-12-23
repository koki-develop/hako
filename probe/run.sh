#!/usr/bin/env bash
# A probe, not for merge (DEV-406): what the new way says after the old login
# item was switched off in System Settings, and what the checks can rely on.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ "${CI:-}" == true ]] || exit 1
LIMIT=480 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
for name in app ui; do
  swiftc -O -swift-version 5 "$name.swift" -o "$name-bin" 2>&1 | grep error:
  [[ -x "$name-bin" ]] || exit 1
done
w=$(mktemp -d)
app=/Applications/Kakunin.app
old=~/Library/LaunchAgents/Kakunin.plist
mkdir -p ~/Library/LaunchAgents

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
ui() { at_most 25 ./ui-bin "$@"; }
k() { at_most 10 "$app/Contents/MacOS/kakunin" "$@"; }
rows() { ui dump | grep -i 'kakunin\|koki\|hako' | tr -s ' '; }
again() { ui quit; ui open; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 640 -s formatOptions 30 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
make_app() { # <where>
  rm -rf "$1"
  mkdir -p "$1/Contents/MacOS"
  cp app-bin "$1/Contents/MacOS/kakunin"
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>me.koki.kakunin</string><key>CFBundleExecutable</key><string>kakunin</string><key>CFBundleName</key><string>Kakunin</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>1.0</string><key>CFBundleVersion</key><string>1.0</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$1" 2>/dev/null
}
write_old() { # <label> <program> <file>
  cat >"$3" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>Label</key><string>$1</string><key>AssociatedBundleIdentifiers</key><array></array><key>ProgramArguments</key><array><string>$2</string><string>--login</string></array><key>RunAtLoad</key><true/></dict></plist>
P
}

measure() {
  part "1. the old item, switched off in System Settings, then the new way"
  make_app "$app"
  write_old Kakunin "$app/Contents/MacOS/kakunin" "$old"
  sleep 3
  k legacy "$old"; k status
  ui open; ui toggle kakunin; sleep 2
  k legacy "$old"; k status
  k register; sleep 2; k status
  part "   the old file deleted"
  rm "$old"; sleep 2
  k legacy "$old"; k status
  again; rows; shot after-old-off
  k register; sleep 1; k status
  part "   what the button in Hako is to open"
  ui quit; k settings; sleep 5
  osascript -e 'tell application "System Events" to get name of first process whose frontmost is true'
  rows
  if [[ "$(k status)" != *enabled* ]]; then ui toggle Kakunin; sleep 2; k status; fi
  k unregister; sleep 1; k status

  part "2. from a disk image that is mounted to read alone"
  mkdir "$w/src" "$w/mnt"
  make_app "$w/src/Kakunin.app"
  rm -rf "$app"
  hdiutil create -quiet -srcfolder "$w/src" -volname Kakunin "$w/k.dmg"
  diskutil image attach --readOnly --nobrowse --mountPoint "$w/mnt" "$w/k.dmg" >/dev/null
  m="$w/mnt/Kakunin.app/Contents/MacOS/kakunin"
  at_most 10 "$m" status; at_most 10 "$m" register; sleep 1; at_most 10 "$m" status
  again; rows
  at_most 10 "$m" unregister; at_most 10 "$m" status
  diskutil eject "$w/mnt" >/dev/null

  part "3. deleted through System Events, as the zap of Homebrew does"
  make_app "$app"
  k register; sleep 1; k status
  at_most 20 osascript -e 'tell application "System Events" to get the name of every login item'
  at_most 20 osascript -e 'tell application "System Events" to delete every login item whose name is "Kakunin"'
  echo "said: $?"; sleep 1; k status
  k register; k status
  part "   after the app is gone"
  rm -rf "$app"; sleep 2
  at_most 20 osascript -e 'tell application "System Events" to get the name of every login item'
  at_most 20 osascript -e 'tell application "System Events" to delete every login item whose name is "Kakunin"'
  echo "said: $?"
  make_app "$app"; sleep 2; k status; k unregister

  part "4. Hako v0.3.0 on, and its file deleted: does Koki Sato stay in the list"
  curl -fsSL -o "$w/hako.dmg" https://github.com/koki-develop/hako/releases/download/v0.3.0/Hako_0.3.0_aarch64.dmg
  mkdir "$w/hako" && diskutil image attach --readOnly --nobrowse --mountPoint "$w/hako" "$w/hako.dmg" >/dev/null
  rm -rf /Applications/Hako.app
  cp -R "$w/hako/Hako.app" /Applications/
  hako=~/Library/LaunchAgents/Hako.plist
  write_old Hako /Applications/Hako.app/Contents/MacOS/hako "$hako"
  sleep 3; k legacy "$hako"; again; rows
  rm "$hako"; sleep 3; k legacy "$hako"; again; rows; shot old-file-deleted
  part "   off, then its file written anew"
  write_old Hako /Applications/Hako.app/Contents/MacOS/hako "$hako"; sleep 3
  again; ui toggle "Koki Sato"; sleep 2; k legacy "$hako"
  rm "$hako"; sleep 2; again; rows; shot old-off-deleted
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

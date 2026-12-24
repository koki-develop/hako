#!/usr/bin/env bash
# A probe, not for merge: what two panes of System Settings look like in Japanese.
# Only for a Mac of CI, which is thrown away: it changes its language and permissions.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1
LIMIT=300 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
w=$(mktemp -d)
id=me.koki.hako.probe
a="/Applications/Hako.app"
p="$a/Contents/MacOS/Hako"
mkdir -p "$a/Contents/MacOS"
swiftc -O -swift-version 5 main.swift -o "$p" 2>&1 | grep error:
[[ -x $p ]] || exit 1
plutil -create xml1 "$a/Contents/Info.plist"
for pair in CFBundleIdentifier=$id CFBundleExecutable=Hako CFBundleName=Hako CFBundlePackageType=APPL; do
  plutil -insert "${pair%%=*}" -string "${pair#*=}" "$a/Contents/Info.plist"
done
codesign --force --sign - "$a"
d="$w/drive"
cp "$p" "$d"
codesign --force --sign - "$d"

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 1000 -s formatOptions 45 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
settings() {
  pkill -x "System Settings"
  sleep 1
  open "x-apple.systempreferences:com.apple.preference.security?$1"
  sleep 7
}

measure() {
  local db="$HOME/Library/Application Support/com.apple.TCC/TCC.db" value
  defaults write -g AppleLanguages -array ja-JP en-US
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$a"
  open -n "$a" --args trust
  part "the Finder, not allowed"
  sudo sqlite3 -cmd ".timeout 5000" "$db" \
    "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) values ('kTCCServiceAppleEvents', '$id', 0, 0, 4, 1, 0, 'com.apple.finder', 0)"
  settings Privacy_Automation
  sleep 6
  shot automation
  at_most 25 "$d" pane
  "$d" click 403 252
  sleep 2
  shot automation-open
  "$d" click 403 "$((252 + 82))"
  sleep 2
  shot automation-more
  part "pasting"
  defaults write "$id" EnablePasteboardPrivacyDeveloperPreview -bool yes
  sudo sqlite3 "$db" "select service, client, auth_value from access"
  for value in 0 1; do
    sudo sqlite3 -cmd ".timeout 5000" "$db" \
      "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('kTCCServicePasteboard', '$id', 0, $value, 4, 1, 0)"
    settings Privacy_Pasteboard
    sleep 5
    shot "pasteboard-$value"
    at_most 25 "$d" pane AXPopUpButton
    sleep 2
    shot "pasteboard-$value-open"
  done
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x Hako
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

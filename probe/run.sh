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
a="$w/Hako.app"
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
  part "the steps in the fonts of the Mac"
  at_most 25 "$d" snap "$PWD/steps.html" "$w/steps.tiff"
  sips -s format jpeg -s formatOptions 60 "$w/steps.tiff" --out "$w/steps.jpg" >/dev/null &&
    echo "=== picture steps $(base64 -i "$w/steps.jpg")"
  defaults write -g AppleLanguages -array ja-JP en-US
  part "the Finder, not allowed"
  sqlite3 -cmd ".timeout 5000" "$HOME/Library/Application Support/com.apple.TCC/TCC.db" \
    "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) values ('kTCCServiceAppleEvents', '$id', 0, 0, 4, 1, 0, 'com.apple.finder', 0)"
  settings Privacy_Automation
  shot automation
  at_most 25 "$d" settings show
  part "pasting, once asked"
  defaults write "$id" EnablePasteboardPrivacyDeveloperPreview -bool yes
  "$d" copy text
  open -n --stdout "$w/out" "$a" --args read
  sleep 3
  pkill -USR1 -x Hako
  sleep 4
  shot asked
  at_most 20 "$d" alert "許可しない"
  sleep 2
  cat "$w/out"
  settings Privacy_Pasteboard
  shot pasteboard
  at_most 25 "$d" settings show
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

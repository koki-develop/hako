#!/usr/bin/env bash
# A probe, not for merge: what a running app sees when its permission changes,
# and what a read of the clipboard that does not return holds up.
# Only for a Mac of CI, which is thrown away: it changes the permissions.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1
LIMIT=660 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
w=$(mktemp -d)
id=me.koki.hako.probe
a="$w/Probe.app"
p="$a/Contents/MacOS/Probe"
mkdir -p "$a/Contents/MacOS"
swiftc -O -swift-version 5 main.swift -o "$p" 2>&1 | grep error:
[[ -x $p ]] || exit 1
plutil -create xml1 "$a/Contents/Info.plist"
for pair in CFBundleIdentifier=$id CFBundleExecutable=Probe CFBundleName=Probe CFBundlePackageType=APPL; do
  plutil -insert "${pair%%=*}" -string "${pair#*=}" "$a/Contents/Info.plist"
done
codesign --force --sign - "$a"
# What drives it is another program, so that it has no part in the permission.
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
db="/Library/Application Support/com.apple.TCC/TCC.db"
rows() { sudo sqlite3 "$db" "select service, auth_value from access where client='$id'" | tr '\n' ' '; }
write() {
  sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('kTCCServiceAccessibility', '$id', 0, $1, 4, 1, 0)"
}
# Starts the app by itself, as the user would, so that it has no permission of
# this shell, and leaves its number in `app`.
begin() {
  : >"$w/out"
  open -n --stdout "$w/out" "$a" --args "$1"
  for _ in $(seq 50); do
    app=$(sed -n 's/.*ready //p' "$w/out")
    [[ -n $app ]] && return
    sleep 0.1
  done
  echo "the app did not start"
}
said=0
news() { tail -n "+$((said + 1))" "$w/out"; said=$(wc -l <"$w/out"); }
# Whether ⌘V arrives, from the app itself and from a child of it.
pastes() {
  local from f
  sleep 3
  news
  echo "  in the record: $(rows)"
  for from in itself child; do
    pkill -x TextEdit
    sleep 0.4
    f="$w/$RANDOM.txt"
    : >"$f"
    open -a TextEdit "$f"
    sleep 1.3
    at_most 10 "$d" enter "$app" "$from"
  done
  pkill -x TextEdit
}
settings() {
  pkill -x "System Settings"
  sleep 0.5
  open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
  sleep 5
}

permission() {
  part "the permission changes while the app runs"
  for right in system.preferences system.preferences.security system.preferences.accessibility; do
    sudo security authorizationdb write "$right" allow 2>&1 | tail -1
  done
  sudo tccutil reset Accessibility "$id"
  local turn
  for turn in first second; do
    part "asks, the $turn time"
    open -n --stdout "$w/ask" "$a" --args ask
    sleep 2.5
    shot "ask-$turn"
    at_most 20 "$d" alert Deny
    sleep 1.5
    cat "$w/ask"
    echo "  in the record: $(rows)"
  done
  sudo tccutil reset Accessibility "$id"
  begin paste
  part "never allowed"; pastes
  part "allowed, by a row in the record"; write 2; pastes
  settings; shot list
  part "off, by the switch of System Settings"; at_most 20 "$d" settings switch; sleep 1; shot off; pastes
  part "on, by the switch of System Settings"; settings; at_most 20 "$d" settings switch; sleep 1; shot on; pastes
  part "removed, by the button of System Settings"; settings; at_most 20 "$d" settings remove; sleep 1; shot removed; pastes
  part "allowed again, by a row"; write 2; pastes
  part "removed, by tccutil"; sudo tccutil reset Accessibility "$id"; pastes
  part "allowed again, by a row, with tccd started again"; write 2; sudo pkill -x tccd; pastes
  part "off, by a row, with tccd started again"; write 0; sudo pkill -x tccd; pastes
  kill "$app"
  pkill -x "System Settings"
}

reading() {
  part "a read that does not return"
  said=0
  begin read
  sleep 1
  open -n --stdout "$w/hang" "$a" --args hang
  sleep 1.5
  kill -USR2 "$app"; sleep 0.3
  kill -USR1 "$app"
  sleep 8
  kill -USR2 "$app"; sleep 0.3
  news
  cat "$w/hang"
  pkill -x Probe
  sleep 0.5

  defaults write "$id" EnablePasteboardPrivacyDeveloperPreview -bool yes
  local copied button
  for copied in "" text; do
    for button in Allow Don; do
      part "asks first, the clipboard holds '${copied:-nothing}', then $button"
      tccutil reset Pasteboard "$id"
      said=0
      if [[ -n $copied ]]; then "$d" copy "$copied"; else "$d" copy; fi
      begin read
      sleep 1.5
      kill -USR2 "$app"; sleep 0.3
      kill -USR1 "$app"
      sleep 4
      shot "asks-${copied:-nothing}-$button"
      kill -USR2 "$app"; sleep 0.3
      news
      at_most 20 "$d" alert "$button"
      sleep 1.5
      echo "  after the answer"
      news
      kill -USR1 "$app"
      sleep 2
      echo "  read once more"
      news
      at_most 20 "$d" alert "$button"
      pkill -x Probe
      sleep 0.5
    done
  done
}

(permission; reading; part "end") &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x Probe
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

#!/usr/bin/env bash
# A probe, not for merge (DEV-454): what an app may move to the Trash with each
# permission, and what quitting another app takes.
# Expects a Mac of CI that is thrown away: it writes in the TCC databases, and
# moves apps and their files to the Trash.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true ]] || exit 1
LIMIT=660 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
csrutil status
w=$(mktemp -d)
swiftc -O -swift-version 5 main.swift -o "$w/prog" 2>&1 | grep error:
[[ -x $w/prog ]] || exit 1

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 800 -s formatOptions 35 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
# An app around the program: where, its identifier, its entitlements.
bundle() {
  mkdir -p "$1/Contents/MacOS"
  cp "$w/prog" "$1/Contents/MacOS/Probe"
  plutil -create xml1 "$1/Contents/Info.plist"
  local pair
  for pair in CFBundleIdentifier="$2" CFBundleExecutable=Probe CFBundleName=Probe CFBundlePackageType=APPL NSAppleEventsUsageDescription=probe; do
    plutil -insert "${pair%%=*}" -string "${pair#*=}" "$1/Contents/Info.plist"
  done
  if [[ -n ${3:-} ]]; then
    codesign --force --sign - --entitlements "$3" "$1" 2>/dev/null
  else
    codesign --force --sign - "$1" 2>/dev/null
  fi
}
# Runs a case of the app that has a permission, opened by itself so that the
# permission asked for is its own. A picture is taken when it takes long.
as() {
  local who=$1
  shift
  : >"$w/out"
  open -n -W --stdout "$w/out" "$w/$who.app" --args "$@" 2>/dev/null &
  local job=$! i
  for ((i = 0; i < 28; i++)); do
    sleep 0.25
    kill -0 "$job" 2>/dev/null || break
  done
  if kill -0 "$job" 2>/dev/null; then
    echo "  still waiting after 7 s"
    ((waits++ < 9)) && shot "$who-$2-${3##*/}"
    pkill -9 -x Probe
    kill "$job" 2>/dev/null
    osascript -e 'tell application "System Events" to key code 53' >/dev/null 2>&1
  fi
  wait "$job" 2>/dev/null
  cat "$w/out"
}
waits=0
allow() { # service, identifier, database
  sudo sqlite3 "$3" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags, indirect_object_identifier_type, indirect_object_identifier) values ('$1', '$2', 0, 2, 4, 1, 0, 0, '${4:-UNUSED}')" || echo "  could not write $1"
}

lib="$HOME/Library"
donor=""
# Makes what is thrown away: an app of someone else, one of root, and files.
targets() {
  sudo rm -rf /Applications/Probe*.app
  cp -Rc "$donor" "/Applications/ProbeMine.app"
  sudo cp -Rc "$donor" "/Applications/ProbeRoot.app"
  sudo chown -R root:wheel "/Applications/ProbeRoot.app"
  mkdir -p "$lib/Application Support/ProbeVictim" "$lib/Caches/com.example.victim"
  echo x >"$lib/Application Support/ProbeVictim/x"
  echo x >"$lib/Caches/com.example.victim/x"
  defaults write com.example.victim2 a 1
  at_most 15 open -n -W --stdout "$w/v" "$w/victim.app" --args victim
}
each() { # who, how
  local path
  targets
  for path in "/Applications/ProbeMine.app" "/Applications/ProbeRoot.app" \
    "$lib/Containers/com.example.victim" "$lib/Group Containers/group.com.example.victim" \
    "$lib/Application Support/ProbeVictim" "$lib/Caches/com.example.victim" "$lib/Preferences/com.example.victim2.plist"; do
    if ! sudo test -e "$path"; then
      echo "$1 $2 ${path##*/}: not there"
      continue
    fi
    echo "$1 $2 ${path/$HOME/~}: $(as "$1" trash "$2" "$path" | tr '\n' ' ' | cut -c1-400)"
    sudo test -e "$path" && echo "  (it is still there)"
  done
}

measure() {
  part "what is on this Mac"
  local app
  for app in /Applications/*.app; do echo "  $(stat -f '%Su:%Sg' "$app") $(du -sm "$app" | cut -f1) MB ${app##*/}"; done
  for app in "Firefox" "Google Chrome" "Microsoft Edge" "Safari"; do
    [[ -d "/Applications/$app.app" ]] && donor="/Applications/$app.app" && break
  done
  echo "  the apps thrown away are copies of $donor"

  cat >"$w/box.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>com.apple.security.app-sandbox</key><true/>
<key>com.apple.security.application-groups</key><array><string>group.com.example.victim</string></array>
</dict></plist>
P
  bundle "$w/victim.app" com.example.victim "$w/box.plist"
  local who
  for who in none control bundles finder disk; do bundle "$w/$who.app" "me.koki.probe.$who"; done
  local all="/Library/Application Support/com.apple.TCC/TCC.db"
  local mine="$lib/Application Support/com.apple.TCC/TCC.db"
  allow kTCCServiceAccessibility me.koki.probe.control "$all"
  allow kTCCServiceSystemPolicyAppBundles me.koki.probe.bundles "$all"
  allow kTCCServiceSystemPolicyAppBundles me.koki.probe.bundles "$mine"
  allow kTCCServiceAppleEvents me.koki.probe.finder "$mine" com.apple.finder
  allow kTCCServiceSystemPolicyAllFiles me.koki.probe.disk "$all"
  sudo pkill tccd
  sleep 1

  part "what it may read"
  targets
  cat "$w/v"
  for who in none control; do
    echo "$who:"
    as "$who" read "$lib/Containers" "$lib/Containers/com.example.victim" "$lib/Group Containers" \
      "$lib/Group Containers/group.com.example.victim" "$lib/Application Support" "/Applications/ProbeMine.app"
  done

  part "with the permission Hako is to have"
  each control recycle
  each control item
  part "with none"
  each none recycle
  each none item
  part "with App Management"
  each bundles recycle
  each bundles item
  part "through the Finder"
  each finder finder
  part "with Full Disk Access"
  each disk item
  shot trash
  part "the Finder, asked with no permission, and with the one Hako is to have"
  targets
  as none trash finder /Applications/ProbeMine.app
  as control trash finder /Applications/ProbeMine.app

  part "where the Finder would put them back"
  sudo strings -e b "$HOME/.Trash/.DS_Store" | grep -i -E 'Applications|Library' | sort | uniq -c | head -20
  sudo ls "$HOME/.Trash" | head -40

  part "quitting"
  open -a TextEdit
  open -a Calculator
  sleep 3
  as none quit com.apple.TextEdit terminate
  as none quit com.apple.calculator force
  echo unsaved >"$w/doc.txt"
  open -a TextEdit "$w/doc.txt"
  sleep 2
  osascript -e 'tell application "System Events" to keystroke "z"' 2>/dev/null
  as none quit com.apple.TextEdit terminate
  open "/Applications/Safari.app"
  sleep 3
  as none quit com.apple.Safari terminate

  part "the groups in the signatures"
  as none groups

  part "what tccd says"
  at_most 60 log show --last 12m --style compact --predicate 'process == "tccd" AND eventMessage CONTAINS "me.koki.probe"' 2>/dev/null |
    grep -E 'AUTHREQ_RESULT|AUTHREQ_ATTRIBUTION|Prompt|deny|Denied|denied' | cut -c1-420 >"$w/tccd"
  grep -o -E 'me.koki.probe.[a-z]+|kTCCService[A-Za-z]+|authValue=[0-9]+|authReason=[0-9]+' "$w/tccd" | paste -sd' ' - | fold -w 900 | head -40
  grep -c . "$w/tccd"
  head -60 "$w/tccd"
  part "end"
}

measure &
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

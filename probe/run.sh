#!/usr/bin/env bash
# A probe, not for merge: how soon after the panel hides ⌘V reaches the app
# before it, and how macOS gives the permission to press it.
# Expects a Mac of CI: it writes in the TCC database, which macOS keeps the
# permissions in.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true ]] || exit 1
LIMIT=600 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
w=$(mktemp -d)
a="$w/Probe.app"
p="$a/Contents/MacOS/Probe"
mkdir -p "$a/Contents/MacOS"
swiftc -O -swift-version 5 main.swift -o "$p" 2>&1 | grep error:
[[ -x $p ]] || exit 1
plutil -create xml1 "$a/Contents/Info.plist"
for pair in CFBundleIdentifier=me.koki.hako.probe CFBundleExecutable=Probe CFBundleName=Probe CFBundlePackageType=APPL; do
  plutil -insert "${pair%%=*}" -string "${pair#*=}" "$a/Contents/Info.plist"
done
codesign --force --sign - "$a"

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 900 -s formatOptions 40 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
# An empty document in TextEdit, in front: txt or rtf.
document() {
  pkill -x TextEdit
  sleep 0.5
  local f
  f="$w/$RANDOM.$1"
  if [[ $1 == rtf ]]; then printf '{\\rtf1\\ansi }' >"$f"; else : >"$f"; fi
  open -a TextEdit "$f"
  sleep 1.5
}
# One paste: way, source, what, text, shift or plain, kind of document.
once() {
  document "$6"
  "$p" app "$1" "$2" "$3" "$4" >"$w/out" 2>&1 &
  local app=$!
  sleep 1
  echo "$1 $2 $3 $5: $(at_most 10 "$p" enter "$app" "$5")"
  sleep 0.5
  kill "$app" 2>/dev/null
  wait "$app" 2>/dev/null
  grep -v ^ready "$w/out"
}

measure() {
  part "how soon ⌘V may be pressed"
  local round way from
  for round in 1 2 3; do
    for way in turn next key 10 30 60; do once "$way" none text "round$round" plain txt; done
  done
  part "with Shift held, as for the text alone"
  for from in none private session; do
    for round in 1 2; do once key "$from" text "shift$round" shift txt; done
  done
  part "what is pasted"
  once key none rtf bold plain rtf
  shot rtf
  once key none png x plain rtf
  shot png
  mkdir -p "$w/to" "$w/from"
  echo one >"$w/from/one.txt"
  echo two >"$w/from/two.txt"
  open "$w/to"
  sleep 2
  "$p" app key none files "$w/from/one.txt|$w/from/two.txt" >"$w/out" 2>&1 &
  local app=$!
  sleep 1
  at_most 10 "$p" enter "$app" plain >/dev/null
  sleep 1
  kill "$app"
  echo "in the folder: $(cd "$w/to" && echo *)"

  # Opened by itself, the app has no permission of the shell that started it.
  part "the permission"
  pkill -x TextEdit
  open -n -W --stdout "$w/t1" "$a" --args trust; cat "$w/t1"
  open -n --stdout "$w/t2" "$a" --args ask
  sleep 4
  shot asked
  cat "$w/t2"
  pkill -x Probe
  open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
  sleep 6
  shot settings
  local db="/Library/Application Support/com.apple.TCC/TCC.db"
  sudo sqlite3 "$db" ".schema access" | head -30
  sudo sqlite3 "$db" "select service, client, auth_value, auth_reason, length(csreq) from access where service like '%Accessib%' or service like '%PostEvent%'"
  sudo sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags) values ('kTCCServiceAccessibility', 'me.koki.hako.probe', 0, 2, 4, 1, 0)"
  open -n -W --stdout "$w/t3" "$a" --args trust
  echo "after writing it: $(cat "$w/t3")"
  sleep 2
  shot granted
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

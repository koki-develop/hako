#!/usr/bin/env bash
# Opens the same page in a few apps and runs the probe on each.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers
work="$(mktemp -d)"
swiftc -O -o "$work/probe" probe.swift || exit 1
log="$work/log"
touch "$log"
python3 server.py 8123 page.html "$log" &
url() { echo "http://127.0.0.1:8123/?app=$1&$2"; }

measure() {
  local name="$1" process="$2" kind="$3" family="$4" pid=""
  for _ in {1..40}; do
    pid="$(pgrep -xo "$process")" && break
    sleep 0.5
  done
  sleep 4
  if [[ -z "$pid" ]]; then
    echo "== $name: not running"
  else
    "$work/probe" "$pid" "$name" "$log" "$kind" "$family" || echo "== $name: the probe failed"
  fi
  killall "$process" 2>/dev/null
  sleep 2
}

seq -f 'Line %g. Most people open a new tool expecting it to work the way the last one did.' 1 400 >"$work/text.txt"
open -a TextEdit "$work/text.txt"
sleep 4
osascript -e 'tell application "System Events" to tell process "TextEdit" to set value of attribute "AXSelectedTextRange" of text area 1 of scroll area 1 of window 1 to {900, 980}'
measure TextEdit TextEdit text TextEdit.app

for kind in text area; do
  open -a Safari "$(url Safari "$kind")"
  measure Safari Safari "$kind" Safari
  open -na "Google Chrome" --args --no-first-run --no-default-browser-check "--user-data-dir=$work/chrome-$kind" "$(url Chrome "$kind")"
  measure Chrome "Google Chrome" "$kind" "Google Chrome"
done
open -a Firefox "$(url Firefox text)"
measure Firefox firefox text Firefox.app

npm install --prefix "$work" --no-audit --no-fund electron@45.8.2 >/dev/null 2>&1
for kind in text area; do
  PROBE_URL="$(url Electron "$kind")" "$work/node_modules/.bin/electron" electron.js >/dev/null 2>&1 &
  measure Electron Electron "$kind" Electron.app
done
screencapture -x "$work/last.png"
kill %1

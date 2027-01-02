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
  sleep 9
  if [[ -z "$pid" ]]; then
    echo "== $name: not running"
  else
    perl -e 'alarm 75; exec @ARGV' "$work/probe" "$pid" "$name" "$log" "$kind" "$family" || echo "== $name: the probe failed"
  fi
  killall "$process" 2>/dev/null
  sleep 2
}

seq -f 'Line %g. Most people open a new tool expecting it to work the way the last one did.' 1 400 >"$work/text.txt"
# The browsers by their binaries: `open` never came back for a Chrome with arguments.
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --no-first-run --no-default-browser-check \
  "--user-data-dir=$work/chrome" --use-mock-keychain "$(url Chrome text)" >/dev/null 2>&1 &
measure Chrome "Google Chrome" text "Google Chrome"

npm install --prefix "$work" --no-audit --no-fund electron@45.8.2 2>&1 | tail -3
PROBE_URL="$(url Electron text)" "$work/node_modules/.bin/electron" --use-mock-keychain "$PWD/electron.js" \
  >"$work/electron.txt" 2>&1 &
measure Electron Electron text Electron.app
head -c 1500 "$work/electron.txt"

mkdir "$work/firefox"
/Applications/Firefox.app/Contents/MacOS/firefox -profile "$work/firefox" -no-remote "$(url Firefox text)" >/dev/null 2>&1 &
measure Firefox firefox text Firefox.app

open -a TextEdit "$work/text.txt"
measure TextEdit TextEdit text TextEdit.app
open -a Safari "$(url Safari text)"
measure Safari Safari text Safari
kill %1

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
npm install --prefix "$work" --no-audit --no-fund electron@45.8.2 2>&1 | tail -3
PROBE_URL="$(url Electron text)" "$work/node_modules/.bin/electron" --use-mock-keychain "$PWD/electron.cjs" \
  >"$work/electron.txt" 2>&1 &
measure Electron Electron text Electron.app
head -c 1500 "$work/electron.txt"

mkdir "$work/firefox"
# Without the pages of the first start, which lie over the one to measure.
printf 'user_pref("%s", false);\n' browser.preonboarding.enabled browser.aboutwelcome.enabled >"$work/firefox/user.js"
/Applications/Firefox.app/Contents/MacOS/firefox -profile "$work/firefox" -no-remote "$(url Firefox text)" >/dev/null 2>&1 &
measure Firefox firefox text Firefox.app

kill %1

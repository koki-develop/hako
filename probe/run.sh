#!/usr/bin/env bash
# A probe, not for merge: whether the actions can show outside the launcher's glass.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=400 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep -A3 error:
[[ -x prog ]] || exit 1
p="$PWD/prog"
mkdir -p shots

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

look() { # dark or light, less transparency or not
  at_most 20 osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $1"
  defaults write com.apple.universalaccess reduceTransparency -bool "$2"
  sleep 2
}

measure() {
  # The window behind is another process, to see which one a click goes to.
  part "dark, with glass"
  look true false
  for how in glass hud; do
    for shadow in page system; do
      part "$how, the shadow of the actions from the $shadow"
      at_most 40 "$p" launcher "$how" "$shadow" "$PWD/shots/dark-$how-$shadow"
    done
  done
  part "light, with glass"
  look false false
  at_most 40 "$p" launcher glass page "$PWD/shots/light-glass-page"
  at_most 40 "$p" launcher glass system "$PWD/shots/light-glass-system"
  part "dark, less transparency"
  look true true
  at_most 40 "$p" launcher glass page "$PWD/shots/dark-opaque-page"
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x prog
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

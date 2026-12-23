#!/usr/bin/env bash
# A probe, not for merge (DEV-398): the panes of System Settings and what opens them.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=540 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

measure() {
  part "what there is"
  at_most 60 "$p" list
  part "opening each, in English"
  at_most 330 "$p" open en | grep --line-buffered -v '^@@'
  part "opening each, in Japanese"
  pkill -x "System Settings"
  sleep 1
  defaults write com.apple.systempreferences AppleLanguages -array ja
  at_most 90 "$p" open ja | grep --line-buffered -v '^@@'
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

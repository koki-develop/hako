#!/usr/bin/env bash
# A probe, not for merge: how a hot key and an event tap tell of the same key, and
# which panel has the keyboard once another hides.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=300 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
measure() {
  part "the keys and the panels"
  at_most 240 "$p"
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

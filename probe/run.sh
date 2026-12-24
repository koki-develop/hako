#!/usr/bin/env bash
# A probe, not for merge: whether a second panel can take the keyboard over a
# first one that stays, and what a paste and an input method do then.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=240 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep -A6 error:
[[ -x prog ]] || exit 1

./prog &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

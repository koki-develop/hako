#!/usr/bin/env bash
# A probe, not for merge: why a bookmark of a renamed file on ExFAT gives its old place.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=780 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"
w=$(mktemp -d)

part() { echo "--- $* ($(date +%T))"; }
# The most wanted first, what may hang last.
measure() {
  "$p" "$w"
  [[ $(sw_vers -productVersion) == 26* ]] || return
  part "the two tests as they are"
  cd ../src-tauri || return
  t=clipboard::files::platform::tests::probe_of_two_tests_at_once
  HAKO_PROBE_BEFORE=1 HAKO_PROBE_TIMES=30 cargo test --lib -- --exact "$t" --nocapture 2>&1 | grep -v Compiling | tail -40
  part "with one disk at a time"
  HAKO_PROBE_TIMES=30 cargo test --lib -- --exact "$t" --nocapture 2>&1 | tail -40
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

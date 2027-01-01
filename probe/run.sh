#!/usr/bin/env bash
# A probe, not for merge: who gets Control+Command+Space, a hot key or the emoji viewer of macOS.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=360 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"
w=$(mktemp -d)

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
# Puts a small picture of the screen in the log, as base64.
shot() {
  at_most 10 screencapture -x -t jpg "$w/s.jpg" &&
    sips -Z 640 -s formatOptions 30 "$w/s.jpg" >/dev/null &&
    echo "=== picture $1 $(base64 -i "$w/s.jpg")"
}
# Runs two commands by turns: the plain one shows what the other one changes.
alternate() {
  local times=$1 i
  for ((i = 1; i <= times; i++)); do
    echo "$i without: $(at_most 20 bash -c "$2")"
    echo "$i with:    $(at_most 20 bash -c "$3")"
  done
}

# The most wanted first, what may hang last.
measure() {
  part "TextEdit in front"
  echo words >"$w/a.txt"
  at_most 20 open -a TextEdit "$w/a.txt"
  sleep 3
  alternate 5 "$p" "$p register"
  part "with the viewer, if it shows"
  "$p" & sleep 1.8; shot viewer; wait $!
  for other in Finder "System Settings"; do
    part "$other in front"
    at_most 20 open -a "$other"
    sleep 3
    alternate 2 "$p" "$p register"
  done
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

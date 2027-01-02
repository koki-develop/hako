#!/usr/bin/env bash
# A probe, not for merge: what it is to find out, in a line.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=900 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep -A5 error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }


# As on a Mac that made none of them yet.
cold() {
  sudo rm -rf /Library/Caches/com.apple.iconservices.store
  sudo find /private/var/folders -maxdepth 4 -name 'com.apple.iconservices*' -exec rm -rf {} + 2>/dev/null
  sudo pkill -9 -i iconservices
  sleep 1.5
}
style() { defaults write -g AppleIconAppearanceTheme "$1"; killall cfprefsd; sleep 1; }

measure() {
  local how
  part "one that takes long and 8 others, cold: in turn on one thread, then on two"
  for _ in 1 2 3 4; do
    cold; at_most 60 "$p" beside 0
    cold; at_most 60 "$p" beside 1
  done
  part "as after a new style: the Dock and the Finder ask for theirs at the same time"
  style TintedLight
  for _ in 1 2 3 4 5 6; do
    for how in "0 goon" "1 goon" "1 pause" "4 pause"; do
      cold
      killall Dock Finder
      # shellcheck disable=SC2086 # two arguments
      at_most 60 "$p" ask $how 3
    done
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

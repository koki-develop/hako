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
  local how app
  part "one that takes long and 8 others, cold: in turn on one thread, then on two"
  for _ in 1 2 3 4 5; do
    for app in /System/Applications/Shortcuts.app /System/Library/ExtensionKit/Extensions/AboutExtension.appex; do
      for how in 0 1; do
        cold
        at_most 60 "$p" beside "$how" "$app"
      done
    done
  done
  part "the same in Tinted, with the Dock and the Finder at it too"
  style TintedLight
  for _ in 1 2 3 4; do
    for app in /System/Applications/Shortcuts.app /System/Library/ExtensionKit/Extensions/AboutExtension.appex; do
      for how in 0 1; do
        cold
        killall Dock Finder
        at_most 60 "$p" beside "$how" "$app"
      done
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

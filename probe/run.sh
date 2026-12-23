#!/usr/bin/env bash
# A probe, not for merge (DEV-398): the things in System Settings that have an address.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=600 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

measure() {
  defaults write com.apple.systempreferences AppleLanguages -array ja
  part "the names in the tables"
  at="/System/Library/ExtensionKit/Extensions/PowerPreferences.appex/Contents/Resources"
  for key in BATTERY_PREF_TITLE ENERGY_SAVER_PREF_TITLE; do
    for language in ja en; do
      echo "NAME $key $language $(plutil -extract "$language.$key" raw "$at/Localizable.loctable" 2>&1 | head -1)"
    done
  done
  grep -rl BATTERY_PREF_TITLE "$at" | head -5
  part "the tint"
  at_most 40 "$p" tint 40
  part "things that undo"
  at_most 75 "$p" undo 75
  part "each thing left but those of Accessibility"
  at_most 60 "$p" rest 55
  part "each thing left of Accessibility"
  at_most 370 "$p" accessibility 360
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

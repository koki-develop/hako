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
  part "where the things of Desktop & Dock are"
  desktop=/System/Library/ExtensionKit/Extensions/DesktopSettings.appex
  find "$desktop" -type f -size +0 | grep -v -E 'lproj|scripting' | head -20
  plutil -extract ja json -o - "$desktop/Contents/Resources/Localizable.loctable" | tr ',' '\n' | grep -i -E 'corner|stage|search' | head -12
  strings - "$desktop/Contents/MacOS/DesktopSettings" | grep -i -E 'search|anchor|corner' | sort -u | head -40
  strings - "/System/Applications/System Settings.app/Contents/MacOS/System Settings" | grep -i -E 'searchTerm|searchIndex|anchor|\.searchTerms|index' | sort -u | head -60
  part "the search of System Settings"
  touch mark
  # shellcheck disable=SC2024 # this user may write there
  sudo -n fs_usage -w -f pathname -t 32 >fs.txt 2>/dev/null &
  sleep 1
  at_most 45 "$p" search 40
  sleep 1
  sudo -n pkill fs_usage
  grep -i 'System Set\|systemsettin' fs.txt | grep -o '/[^ ].*' | sed -E 's/ {3,}.*//' | grep -i -E 'search|index|\.db|sqlite|terms|Caches|Metadata' | sort | uniq -c | sort -rn | head -40
  sudo -n find "$HOME/Library" "$TMPDIR/.." /private/var/db -newer mark -type f 2>/dev/null | grep -i -E 'setting|preferen|search' | head -30
  echo "files with ホットコーナー:"
  at_most 15 sudo -n grep -rlI -e 'ホットコーナー' "$HOME/Library/Caches" "$HOME/Library/Containers" "$HOME/Library/Group Containers" 2>/dev/null | head
  part "each thing but those of Accessibility"
  at_most 215 "$p" rest 205
  part "each thing of Accessibility"
  at_most 290 "$p" accessibility 280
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

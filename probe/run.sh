#!/usr/bin/env bash
# A probe, not for merge: how smoothly the pages move in WebKit.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=600 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

gunzip -k ./*.html.gz
measure() {
  local i which
  for i in 1 2 3; do
    for which in before after; do
      part "$which bots $i"; at_most 100 "$p" bench "$PWD/$which-bots.html"
      part "$which launcher $i"; at_most 40 "$p" bench "$PWD/$which-launcher.html"
    done
    [[ $i == 1 ]] || continue
    part pictures
    at_most 30 "$p" look "$PWD/after-bots.html" "last('.steps .line')()" fold
    at_most 30 "$p" look "$PWD/after-launcher.html" "document.querySelector('.search').focus();key('k',true)" actions
  done
  part end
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

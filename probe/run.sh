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
  local i which scene page
  for i in 1 2 3 4; do
    for scene in queue output launcher menu workers diff idle; do
      page=bots
      [[ $scene == launcher ]] && page=launcher
      order='before after'; ((i % 2)) || order='after before'
      for which in $order; do
        part "$which $scene $i"
        at_most 45 "$p" bench "$PWD/$which-$page.html" "$scene" 4
      done
    done
    [[ $i == 1 ]] || continue
    part pictures
    at_most 30 "$p" look "$PWD/after-bots.html" "last('.steps .line')()" fold
    at_most 30 "$p" look "$PWD/after-launcher.html" "document.querySelector('.search').focus();key('k',true)" actions
    at_most 30 "$p" look "$PWD/after-bots.html" "document.querySelector('.bots > li:nth-child(1) .fold button').click()" workers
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

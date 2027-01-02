#!/usr/bin/env bash
# A probe, not for merge: what it is to find out, in a line.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=840 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
sysctl -n machdep.cpu.brand_string
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep -A5 error:
[[ -x prog ]] || exit 1
p="$PWD/prog"

part() { echo "--- $* ($(date +%T))"; }
# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }


# The CPU that the agents that make the icons took so far, in seconds.
agent_cpu() {
  ps -Ao time=,comm= | awk 'tolower($0) ~ /iconservices/ {n=split($1,t,":"); s+=t[n-1]*60+t[n]} END {printf "%.2f", s+0}'
}
# As on a Mac that made none of them yet.
cold() {
  sudo rm -rf /Library/Caches/com.apple.iconservices.store
  sudo find /private/var/folders -maxdepth 4 -name 'com.apple.iconservices*' -exec rm -rf {} + 2>/dev/null
  sudo pkill -9 -i iconservices
  sleep 1.5
}
with_agent() {
  local before after
  before=$(agent_cpu)
  at_most 60 "$@"
  after=$(agent_cpu)
  echo "   agents: $before s before, $after s after"
}
style() { defaults write -g AppleIconAppearanceTheme "$1"; killall cfprefsd; sleep 1; }

measure() {
  part "what there is"
  ps -Ao pid,user,time,comm | awk 'tolower($0) ~ /iconservices/'
  sudo find /private/var/folders /Library/Caches -maxdepth 4 -iname '*iconservices*' 2>/dev/null
  part "first time on this Mac, then again in a new process"
  with_agent "$p" all 1 56 400
  with_agent "$p" all 1 56 400
  with_agent "$p" all 1 56 400
  for i in 1 2; do
    part "cold, round $i"
    for n in 1 3 2 4; do cold; with_agent "$p" all $n 56 400; done
  done
  part "cold, other sides"
  for side in 64 128 32; do cold; with_agent "$p" all 1 $side 400; done
  for i in 1 2; do
    part "asked while it makes them ahead, cold, round $i"
    cold; with_agent "$p" ask 0 goon 5
    cold; with_agent "$p" ask 1 goon 5
    cold; with_agent "$p" ask 4 goon 5
    cold; with_agent "$p" ask 4 pause 5
  done
  part "tinted"
  style TintedLight
  with_agent "$p" all 1 56 400
  with_agent "$p" all 1 56 400
  cold; with_agent "$p" ask 0 goon 5
  cold; with_agent "$p" ask 4 goon 5
  cold; with_agent "$p" ask 1 goon 5
  cold; with_agent "$p" all 3 56 400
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

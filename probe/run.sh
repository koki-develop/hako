#!/usr/bin/env bash
# A probe, not for merge (DEV-416): where the checks of before stop when one
# that starts Hako runs first, as in the shards that ran out of time.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
w=$(mktemp -d)

part() { echo "--- $* ($(date +%T))"; }
# Runs checks, and shows where each process is once nothing happened for 40
# seconds, which is longer than any of them waits.
watched() {
  local package=$1 filter=$2 progress size=-1 now still=0 job name
  progress="$w/progress-$RANDOM.txt"
  touch "$progress"
  part "$package: $filter"
  HAKO_CHECKS_PROGRESS="$progress" swift test --package-path "$package" -c release --skip-build \
    --no-parallel --filter "$filter" >"$progress.out" 2>&1 &
  job=$!
  while kill -0 "$job" 2>/dev/null; do
    sleep 1
    now=$(stat -f %z "$progress")
    if [[ "$now" == "$size" ]]; then still=$((still + 1)); else still=0; fi
    size=$now
    if ((still == 40)); then
      echo "+++ it stopped"
      ps -o pid,ppid,stat,etime,sigmask,command -p "$(pgrep -d, -f "swiftpm-testing|osascript|read-clipboard")"
      for name in swiftpm-testing-helper osascript; do
        for pid in $(pgrep -f "$name"); do
          echo "+++ sample of $pid ($name)"
          sudo sample "$pid" 1 -mayDie 2>/dev/null | sed -n '/^Call graph/,/^Total number/p' | cut -c1-220 | head -n 160
          sudo lsof -p "$pid" 2>/dev/null | grep -E "PIPE|FIFO"
        done
      done
      pkill -9 -f swiftpm-testing-helper
      pkill -9 osascript
    fi
  done
  wait "$job"
  part "ended with $?"
  grep -E "✔ Test|✘|error:" "$progress.out"
  cat "$progress"
}

for package in before/checks checks; do
  swift build --package-path "$package" -c release --build-tests 2>&1 | tail -n 1
done
mkdir mounted
hdiutil attach -readonly -nobrowse -mountpoint mounted dmg/*.dmg >/dev/null
export HAKO_APP="$PWD/mounted/Hako.app"
these="Checks/(AppInFront/opened|Copying/(hanging|lateAndSlow))"
watched before/checks "$these"
watched checks "$these"
watched before/checks "$these"
watched checks "$these"
exit 0

#!/usr/bin/env bash
# A probe, not for merge (DEV-411).
set -uo pipefail
sw_vers
export HAKO_PROBE_LOG="$RUNNER_TEMP/front.log"
: >"$HAKO_PROBE_LOG"
swiftc -swift-version 5 -O probe/observe.swift -o "$RUNNER_TEMP/observe" || exit 1
swift build --package-path checks -c release --build-tests 2>&1 | tail -n 3
mkdir "$RUNNER_TEMP/mount"
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/mount" "$1" >/dev/null
export HAKO_APP="$RUNNER_TEMP/mount/Hako.app"
echo "=== lsappinfo metainfo"
lsappinfo metainfo
"$RUNNER_TEMP/observe" "$HAKO_PROBE_LOG" &
observer=$!
HAKO_CHECKS_PROGRESS="$RUNNER_TEMP/progress.txt" \
  swift test --package-path checks -c release --skip-build --no-parallel --filter FrontProbe >"$RUNNER_TEMP/test.txt" 2>&1
kill "$observer"
echo "=== test"
tail -n 5 "$RUNNER_TEMP/test.txt"
echo "=== verdicts"
grep VERDICT "$HAKO_PROBE_LOG"
echo "=== log"
cat "$HAKO_PROBE_LOG"

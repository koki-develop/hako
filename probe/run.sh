#!/usr/bin/env bash
# A probe, not for merge (DEV-416): the checks of copying, twice in a row.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
w=$(mktemp -d)
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

swift build --package-path checks -c release --build-tests 2>&1 | grep -E "error|warning|Compiling|complete" | tail -n 20
xcrun swiftc -O -swift-version 5 probe/main.swift -o "$w/waits" 2>&1 | grep error:
at_most 150 "$w/waits"
mkdir mounted
hdiutil attach -readonly -nobrowse -mountpoint mounted dmg/*.dmg >/dev/null
export HAKO_APP="$PWD/mounted/Hako.app"
for time in 1 2; do
  echo "--- time $time ($(date +%T))"
  export HAKO_CHECKS_PROGRESS="$w/progress-$time.txt"
  at_most 150 swift test --package-path checks -c release --skip-build --no-parallel \
    --filter "Checks/Copying/" >"$w/out" 2>&1
  echo "--- ended with $? ($(date +%T))"
  grep -E "✔ Test|✘|error:" "$w/out"
  grep -vE "^\[" "$HAKO_CHECKS_PROGRESS"
done
exit 0

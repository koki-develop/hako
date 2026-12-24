#!/usr/bin/env bash
# PROBE, not for merge.
set -euo pipefail
[[ "${CI:-}" == true ]] || exit 1
at_most() { perl -e 'alarm shift; exec @ARGV' "$@"; }
checks() {
  local limit="$1" filter="$2"
  HAKO_APP="$PWD/new/Hako.app" at_most "$limit" swift test --package-path checks -c release \
    --skip-build --no-parallel --filter "$filter"
}
prepare() {
  codesign --force --deep --sign - "$1/Hako.app"
}
case "$1" in
build)
  cp probe/Probe.swift checks/Tests/HakoChecks/
  # The app is signed ad hoc here, and may keep no key.
  sed -i '' 's/private static let errorsOfTheMac = \[/&"could not keep the key in the keychain",/' \
    checks/Sources/HakoDriver/Hako.swift
  grep -q "could not keep the key" checks/Sources/HakoDriver/Hako.swift
  swift build --package-path checks -c release --build-tests
  (
    bun run tauri build --no-sign --bundles app
    mkdir new
    cp -R src-tauri/target/release/bundle/macos/Hako.app new/
    prepare new
  )
  ;;
keys)
  checks 260 'Copied/(leavesKeysAndClicks|placeAndTime|overTheSettings|opened|fullScreen|again|announced)'
  ;;
pictures)
  checks 240 'Probe/pictures|Copied/(reads|moreContrast)'
  ;;
voiceover)
  at_most 120 probe/voiceover.sh || true
  osascript probe/listen.applescript >"$RUNNER_TEMP/said" 2>&1 &
  listener=$!
  HAKO_CHECKS_PROGRESS="$RUNNER_TEMP/did" checks 520 'Probe/says' >"$RUNNER_TEMP/out" 2>&1 ||
    tail -n 40 "$RUNNER_TEMP/out"
  kill "$listener" || true
  grep -h "PROBE way" "$RUNNER_TEMP/out" | head -n 60 || true
  python3 -I probe/merge.py "$RUNNER_TEMP/did" "$RUNNER_TEMP/said"
  ;;
esac

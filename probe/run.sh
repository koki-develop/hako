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
  (
    bun run tauri build --no-sign --bundles app
    mkdir new
    cp -R src-tauri/target/release/bundle/macos/Hako.app new/
    prepare new
  )
  mkdir old
  curl -sSfL -o old.dmg https://github.com/koki-develop/hako/releases/download/v0.10.0/Hako_0.10.0_aarch64.dmg
  hdiutil attach -nobrowse -readonly -mountpoint "$PWD/mounted" old.dmg
  cp -R mounted/Hako.app old/
  hdiutil detach mounted
  prepare old
  cp probe/Probe.swift checks/Tests/HakoChecks/
  swift build --package-path checks -c release --build-tests
  swiftc -O -o measure probe/measure.swift
  ;;
keys)
  checks 260 'Copied/(leavesKeysAndClicks|placeAndTime|overTheSettings|opened|fullScreen|again|announced)'
  ;;
measure)
  data="$HOME/Library/Application Support/me.koki.hako"
  mkdir -p "$data"
  : >"$data/hako.db"
  defaults write me.koki.hako askedToTakePictures -string true
  at_most 240 ./measure 5 "$PWD/old/Hako.app" "$PWD/new/Hako.app"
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

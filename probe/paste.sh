#!/usr/bin/env bash
# A try, not for merge: runs the tests of pasting alone.
set -euo pipefail
export HAKO_APP="$PWD/src-tauri/target/release/bundle/macos/Hako.app"
codesign --force --sign - "$HAKO_APP"
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh
tar -czf "$evidence/app.tar.gz" -C "$(dirname "$HAKO_APP")" Hako.app
tests=()
while IFS= read -r id; do tests+=("$id"); done < <(list_tests | grep /Pasting/)
((${#tests[@]} > 0)) || fail "there are no tests of pasting"
restart_finder
run_tests "${tests[@]}"

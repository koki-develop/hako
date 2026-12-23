#!/usr/bin/env bash
# A try, not for merge: runs the tests of pasting alone.
set -euo pipefail
export HAKO_APP="$PWD/src-tauri/target/release/bundle/macos/Hako.app"
codesign --force --sign - "$HAKO_APP"
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh
tar -czf "$evidence/app.tar.gz" -C "$(dirname "$HAKO_APP")" Hako.app
tests=()
while IFS= read -r id; do tests+=("$id"); done < <(list_tests | grep -E '/Pasting/(permission|changes)')
((${#tests[@]} > 0)) || fail "there are no tests of pasting"
restart_finder
failed=0
(run_tests "${tests[@]}") || failed=1
cargo test --manifest-path src-tauri/Cargo.toml --lib clipboard::platform 2>&1 | tail -n 60 || failed=1
exit "$failed"

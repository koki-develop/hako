#!/usr/bin/env bash
# Builds the checks and a Hako that can be told to be broken, and packs both.
set -euo pipefail
swift build --package-path checks -c release --build-tests >"$RUNNER_TEMP/swift.txt" 2>&1 &
checks=$!
bun run tauri build --no-sign --bundles app
codesign --force --deep --sign - src-tauri/target/release/bundle/macos/Hako.app
wait "$checks" || {
  grep -E "error|warning" "$RUNNER_TEMP/swift.txt" | head -n 40
  tail -n 40 "$RUNNER_TEMP/swift.txt"
  exit 1
}
grep -E "warning" "$RUNNER_TEMP/swift.txt" | head -n 20 || true
tar -czf checks.tar.gz checks/.build
tar -czf app.tar.gz -C src-tauri/target/release/bundle/macos Hako.app

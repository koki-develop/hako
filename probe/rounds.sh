#!/usr/bin/env bash
# Runs a share of all the checks once, with the checks and the app another Mac
# built.
set -euo pipefail
tar -xzf checks.tar.gz
tar -xzf app.tar.gz
rm -f /tmp/hako-broken
mkdir dmg
hdiutil create -quiet -volname Hako -srcfolder Hako.app dmg/hako.dmg
sed -i '' 's/^  swift build --package-path .*$/  echo "built on another Mac"/' .github/scripts/swift-checks.sh
began=$SECONDS
failed=0
.github/scripts/check-app.sh dmg/hako.dmg "$1" "$2" >"$RUNNER_TEMP/output.txt" 2>&1 || failed=1
if ((failed == 1)); then
  grep -E "^FAILED|recorded an issue" "$RUNNER_TEMP/output.txt" | cut -c1-900 || true
fi
grep -E "^took |Test run with" "$RUNNER_TEMP/output.txt" || tail -n 30 "$RUNNER_TEMP/output.txt"
echo "=== took $((SECONDS - began)) s, failed: $failed"
exit "$failed"

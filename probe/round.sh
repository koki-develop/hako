#!/usr/bin/env bash
# Runs a share of the checks once, or those of the update, with the checks
# another Mac built and the app CI signed.
set -euo pipefail
tar -xzf checks.tar.gz
sed -i '' 's/^  swift build --package-path .*$/  echo "built on another Mac"/' .github/scripts/swift-checks.sh
began=$SECONDS
failed=0
if [[ "$1" == update ]]; then
  .github/scripts/check-update.sh old/*.dmg old/update.key update/*.app.tar.gz >"$RUNNER_TEMP/output.txt" 2>&1 || failed=1
else
  .github/scripts/check-app.sh dmg/*.dmg "$1" 3 >"$RUNNER_TEMP/output.txt" 2>&1 || failed=1
fi
if ((failed == 1)); then
  grep -E "^FAILED|recorded an issue" "$RUNNER_TEMP/output.txt" | cut -c1-900 || true
fi
grep -E "^took |Test run with" "$RUNNER_TEMP/output.txt" || tail -n 30 "$RUNNER_TEMP/output.txt"
echo "=== took $((SECONDS - began)) s, failed: $failed"
exit "$failed"

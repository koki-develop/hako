#!/usr/bin/env bash
# Runs a shard with the checks another Mac built.
set -euo pipefail
time tar -xzf checks.tar.gz
time swift test list --package-path checks -c release --skip-build | wc -l
# check-app.sh as it is, but with nothing to build.
sed -i '' 's/^  swift build --package-path .*$/  echo "built on another Mac"/' .github/scripts/swift-checks.sh
failed=0
for ((round = 1; round <= $2; round++)); do
  echo "=== round $round"
  .github/scripts/check-app.sh dmg/*.dmg "$1" 3 || failed=$((failed + 1))
  cat "$RUNNER_TEMP/check-evidence/progress.txt" || true
  rm -f "$RUNNER_TEMP/check-evidence/progress.txt"
done
echo "$failed of $2 rounds failed"
((failed == 0))

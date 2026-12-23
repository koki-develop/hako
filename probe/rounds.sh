#!/usr/bin/env bash
# Runs a share of all the checks as many times, with the checks another Mac built.
set -euo pipefail
tar -xzf checks.tar.gz
sed -i '' 's/^  swift build --package-path .*$/  echo "built on another Mac"/' .github/scripts/swift-checks.sh
failed=0
for ((round = 1; round <= $3; round++)); do
  echo "=== round $round"
  began=$SECONDS
  .github/scripts/check-app.sh dmg/*.dmg "$1" "$2" >"$RUNNER_TEMP/output.txt" 2>&1 || {
    failed=$((failed + 1))
    grep -E "^FAILED|recorded an issue" "$RUNNER_TEMP/output.txt" | cut -c1-600
    cp -R "$RUNNER_TEMP/check-evidence" "$RUNNER_TEMP/kept-$round"
  }
  grep -E "^took |Test run with" "$RUNNER_TEMP/output.txt" || tail -n 30 "$RUNNER_TEMP/output.txt"
  echo "=== round $round took $((SECONDS - began)) s"
  rm -rf "$RUNNER_TEMP/check-evidence"
done
echo "$failed of $3 rounds failed"
((failed == 0))

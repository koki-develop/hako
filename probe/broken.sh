#!/usr/bin/env bash
# Runs the checks of the launcher against a Hako that is broken in the ways
# named. Each has to fail one of them, and "none" has to pass them all.
set -uo pipefail
tar -xzf checks.tar.gz
tar -xzf app.tar.gz
export HAKO_APP="$PWD/Hako.app" HAKO_CHECKS_PROGRESS="$RUNNER_TEMP/progress.txt"
killall Finder
sleep 5
wrong=0
for how in "$@"; do
  echo "$how" >/tmp/hako-broken
  : >"$HAKO_CHECKS_PROGRESS"
  if swift test --package-path checks -c release --skip-build --no-parallel \
    --filter "Checks/ShowAndHide/" --filter "Checks/AppInFront/" --filter "Checks/Reopen/reopen\(" \
    >"$RUNNER_TEMP/output.txt" 2>&1; then verdict=passed; else verdict=failed; fi
  echo "=== $how: $verdict"
  grep -E "^(FAILED|--- starting)|Test run with" "$HAKO_CHECKS_PROGRESS" "$RUNNER_TEMP/output.txt" | grep -v starting | cut -d: -f2- | cut -c1-300
  if [[ "$how" == none ]]; then
    [[ "$verdict" == passed ]] || wrong=1
  else
    [[ "$verdict" == failed ]] || wrong=1
  fi
done
exit "$wrong"

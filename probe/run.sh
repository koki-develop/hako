#!/usr/bin/env bash
# A probe, not for merge (DEV-411): on a Mac where macOS brings the Finder
# forward next, whether restart_finder of swift-checks.sh cures it.
set -uo pipefail
front="$(lsappinfo info -only name "$(lsappinfo front)")"
echo "VERDICT in front at the start: $front"
[[ "$front" == *Finder* ]] && exit 0
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh
export HAKO_PROBE_LOG="$RUNNER_TEMP/front.log"
: >"$HAKO_PROBE_LOG"
build_checks 2>&1 | tail -n 3
mkdir "$RUNNER_TEMP/mount"
hdiutil attach -nobrowse -readonly -mountpoint "$RUNNER_TEMP/mount" "$1" >/dev/null
export HAKO_APP="$RUNNER_TEMP/mount/Hako.app"
plain() {
  HAKO_PROBE_WHEN="$1" swift test --package-path checks -c release --skip-build --filter FrontProbe >"$RUNNER_TEMP/plain.txt" 2>&1
  tail -n 1 "$HAKO_PROBE_LOG"
}
plain before | tee "$RUNNER_TEMP/before.txt"
if ! grep -q "in front: Finder" "$RUNNER_TEMP/before.txt"; then
  echo "VERDICT this Mac does not fail"
  exit 0
fi
time restart_finder
plain after
for i in 1 2 3 4 5; do
  if (run_tests "HakoChecks.Checks/Settings/hiddenWhenOpened()") >"$RUNNER_TEMP/check.txt" 2>&1; then
    echo "VERDICT the check that failed, time $i: passed"
  else
    echo "VERDICT the check that failed, time $i: FAILED"
    grep -E "FAILED|ok:" "$RUNNER_TEMP/check.txt"
  fi
done
plain "after the checks"

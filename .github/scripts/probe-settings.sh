#!/usr/bin/env bash
# A probe, not for merge: runs the tests named of
# checks/Tests/HakoChecks/Probe.swift.
#
# usage: probe-settings.sh <names of tests...>
set -euo pipefail

export HAKO_APP=/Applications/Hako.app
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"

build_checks
restart_finder
for name in "$@"; do
  run_tests "$(list_tests | grep -F "/Probe/$name(")"
  sleep 10
  crashes="$(find "$HOME/Library/Logs/DiagnosticReports" -iname '*hako*' 2>/dev/null || true)"
  [[ -z "$crashes" ]] || fail "a Hako crashed: $crashes"
  codesign --verify --deep --strict "$HAKO_APP"
  # The app of a run on main is not notarized.
  spctl --assess --verbose=2 --type execute "$HAKO_APP" || true
  echo "ok: $name passed, and no Hako crashed"
done

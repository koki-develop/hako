#!/usr/bin/env bash
# A probe, not for merge: runs checks/Tests/HakoChecks/Probe.swift on the old Hako
# in /Applications.
#
# usage: probe-settings.sh
set -euo pipefail

export HAKO_APP=/Applications/Hako.app
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"

build_checks
restart_finder
probe="$(list_tests | grep /Probe/)"
run_tests "$probe"
crashes="$(find "$HOME/Library/Logs/DiagnosticReports" -iname '*hako*' 2>/dev/null || true)"
[[ -z "$crashes" ]] || fail "a Hako crashed: $crashes"
codesign --verify --deep --strict "$HAKO_APP"
# The app of a run on main is not notarized.
[[ -n "${PROBE_NEXT:-}" ]] || spctl --assess --verbose=2 --type execute "$HAKO_APP"
echo "ok: the settings stayed, and no Hako crashed"

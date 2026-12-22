#!/usr/bin/env bash
# A probe, not for merge: Tab and the right click in the launcher.
set -euo pipefail
sw_vers
mkdir -p shots mount
gh release download v0.3.0 --repo koki-develop/hako --pattern '*.dmg' --dir dmg
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"
build_checks
diskutil image attach --readOnly --nobrowse --mountPoint "$PWD/mount" dmg/*.dmg
export HAKO_APP="$PWD/mount/Hako.app" PROBE_SHOTS="$PWD/shots"
restart_finder
swift test --package-path checks -c release --skip-build --no-parallel --filter '/Probe/' 2>&1 | tee out.txt || true
grep PROBE out.txt || true

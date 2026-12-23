#!/usr/bin/env bash
# A probe, not for merge: the windows of Hako.
set -euo pipefail
sw_vers
mkdir -p mount
gh run download 51203543826 --repo koki-develop/hako --name hako-unsigned --dir dmg
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"
build_checks
diskutil image attach --readOnly --nobrowse --mountPoint "$PWD/mount" dmg/*.dmg
export HAKO_APP="$PWD/mount/Hako.app"
restart_finder
swift test --package-path checks -c release --skip-build --no-parallel --filter '/Probe/' 2>&1 | tee out.txt || true
echo "=== PROBE"
grep PROBE out.txt || true

#!/usr/bin/env bash
# A probe, not for merge: the new checks fail on main as it is.
set -euo pipefail
sw_vers
mkdir -p mount
gh run download 51182005590 --repo koki-develop/hako --name hako-macos-arm64 --dir dmg
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"
build_checks
diskutil image attach --readOnly --nobrowse --mountPoint "$PWD/mount" dmg/*.dmg
export HAKO_APP="$PWD/mount/Hako.app"
restart_finder
swift test --package-path checks -c release --skip-build --no-parallel --filter '/SearchAndOpen/(tab|rightClick)' || true

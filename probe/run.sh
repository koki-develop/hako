#!/usr/bin/env bash
# A probe, not for merge.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
root="$PWD"
export PROBE_LOOKS="$root/probe/looks.txt"
source .github/scripts/swift-checks.sh
set +e
build_checks || exit 1
ids="$(list_tests)"
restart_finder
probe() { # name, seconds
  echo "--- $1 ($(date +%T))"
  local id
  id="$(grep "$1" <<<"$ids")"
  : >"$workdir/p.txt"
  HAKO_CHECKS_PROGRESS="$workdir/p.txt" perl -e 'alarm shift; exec @ARGV' "$2" \
    swift test --package-path "$checks" -c release --skip-build --no-parallel \
    --filter "$1" >"$workdir/out.txt" 2>&1
  echo "status $? of $id"
  grep -E '^(probe|allowed|FAILED)|could not' "$workdir/p.txt"
  grep -B12 '^FAILED' "$workdir/p.txt" | tail -60
  pgrep -fl hako
  grep -E 'Test run|recorded an issue|error:' "$workdir/out.txt" | head -20
}
mkdir "$workdir/mount"
diskutil image attach --readOnly --nobrowse --mountPoint "$workdir/mount" got/hako-macos-arm64/*.dmg
export HAKO_APP="$workdir/mount/Hako.app"
probe Probe/unread 200
probe Probe/github 400
probe Probe/leftover 150
probe Probe/taken 240
probe Probe/turned 480
echo "--- end ($(date +%T))"
exit 0

#!/usr/bin/env bash
# A probe, not for merge (DEV-419).
set -u
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh
mkdir "$workdir/mount"
diskutil image attach --readOnly --nobrowse --mountPoint "$workdir/mount" "$1"
export HAKO_APP="$workdir/mount/Hako.app"
restart_finder
failed=0
for time in 1 2 3; do
  echo "--- time $time ($(date +%T))"
  export HAKO_CHECKS_PROGRESS="$evidence/progress-$time.txt"
  perl -e 'alarm shift; exec @ARGV' 100 swift test --package-path checks -c release --skip-build --no-parallel \
    --attachments-path "$evidence" --filter 'Checks/Copying/(finder|manyFiles)' >"$workdir/out" 2>&1 || failed=1
  grep -E "✔|✘|error:|Test run" "$workdir/out"
  cat "$HAKO_CHECKS_PROGRESS"
done
exit "$failed"

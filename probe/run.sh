#!/usr/bin/env bash
# A probe, not for merge: the window of the first start on a Mac.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
LIMIT=840 # seconds for all of it, less than timeout-minutes in probe.yml
export CI=true
export HAKO_APP="$PWD/src-tauri/target/release/bundle/macos/Hako.app"
export HAKO_SHOTS="$RUNNER_TEMP/shots"
mkdir -p "$HAKO_SHOTS"
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh

sw_vers
measure() {
  (restart_finder)
  list_tests | grep /Welcome/ >"$workdir/ids"
  cat "$workdir/ids"
  for name in probeEnds probeLooks throughTheEnd hotkeyChosen leaves hidden chooses; do
    echo "--- $name ($(date +%T))"
    ids=()
    while IFS= read -r id; do ids+=("$id"); done < <(grep "$name" "$workdir/ids")
    (run_tests "${ids[@]}") || echo "--- $name FAILED"
    : >"$evidence/progress.txt"
  done
}
measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
for shot in "$HAKO_SHOTS"/*.png "$evidence"/*screen*.png; do
  [[ -f "$shot" ]] || continue
  sips -s format jpeg -s formatOptions 60 "$shot" --out "$workdir/s.jpg" >/dev/null &&
    echo "=== picture $(basename "$shot") $(base64 -i "$workdir/s.jpg")"
done
exit 0

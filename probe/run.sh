#!/usr/bin/env bash
# A probe, not for merge: how long the page of the first start takes.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
LIMIT=540 # seconds for all of it
export CI=true
built="$PWD/src-tauri/target/release/bundle/macos/Hako.app"
export HAKO_APP="$built"
export HAKO_SHOTS="$RUNNER_TEMP/shots"
mkdir -p "$HAKO_SHOTS"
# shellcheck source=.github/scripts/swift-checks.sh
source .github/scripts/swift-checks.sh

film() {
  export PROBE_NAME="$1"
  echo "--- $1 ($(date +%T))"
  (run_tests "$(grep probeFilm "$workdir/ids")") || echo "--- $1 FAILED"
}
fresh() {
  # As installed anew: another copy, and nothing of it or WebKit in memory.
  export HAKO_APP="$RUNNER_TEMP/$1/Hako.app"
  mkdir -p "$RUNNER_TEMP/$1"
  ditto "$built" "$HAKO_APP"
  sync
  sudo purge || echo "--- purge FAILED"
}
measure() {
  (restart_finder)
  list_tests | grep /Welcome/ >"$workdir/ids"
  cat "$workdir/ids"
  film first
  for i in 1 2 3; do
    fresh "fresh$i"
    film "fresh$i"
    film "again$i"
  done
  export HAKO_APP="$built"
  for name in throughTheEnd hotkeyChosen; do
    echo "--- $name ($(date +%T))"
    ids=()
    while IFS= read -r id; do ids+=("$id"); done < <(grep "$name" "$workdir/ids")
    (run_tests "${ids[@]}") || echo "--- $name FAILED"
  done
}
measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -P "$job"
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

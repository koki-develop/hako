#!/usr/bin/env bash
# Checks the built app on a macOS runner by starting it and driving it the way
# a person would, with the Swift tests in checks/.
#
# The tests are shared among several runners, which check at the same time, so
# that they end at about the same time: from the longest to the shortest, each
# test goes to the runner with the least to run so far, by the seconds in
# checks/times.json. One that is not there, such as a new test, counts as the
# average. Every runner works out the same shares, as these depend on the commit
# alone, and so does one that is run again.
#
# It writes how long each test took, which record-times.sh makes
# checks/times.json from.
#
# The tests that update Hako need an old one to update, and are run by
# check-update.sh. Those of the suite Load compare it with an old one, and are run
# by measure-load.sh.
#
# usage: check-app.sh <path to the .dmg> <shard, from 1> <count>
set -euo pipefail

dmg="$1"
shard="$2"
count="$3"
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"

[[ "$shard" =~ ^[1-9][0-9]*$ && "$count" =~ ^[1-9][0-9]*$ && "$shard" -le "$count" ]] ||
  fail "the shard is to be from 1 to the count, not $shard of $count"

# Prints each of the tests named after the number of the runner that takes it,
# from 1 to the count.
share() {
  local count="$1"
  shift
  printf '%s\n' "$@" | jq -Rnr --argjson count "$count" --slurpfile times "$checks/times.json" '
    $times[0] as $times
    | if ($times | type == "object" and length > 0 and all(type == "number")) then .
      else error("checks/times.json does not give the seconds of any test, or not as numbers") end
    | (($times | add) / ($times | length)) as $average
    | reduce ([inputs | {id: ., time: ($times[.] // $average)}] | sort_by(-.time, .id))[] as $test
        ([range($count) | {time: 0, ids: []}];
         (map(.time) | index(min)) as $least
         | .[$least].time += $test.time
         | .[$least].ids += [$test.id])
    | to_entries[]
    | "\(.key + 1) \(.value.ids[])"'
}

build_checks
all=()
while IFS= read -r id; do all+=("$id"); done < <(list_app_tests)
(("${#all[@]}" > 0)) || fail "swift test list lists no tests of the app"
shares="$(share "$count" "${all[@]}")"
shared=0
mine=()
while read -r taker id; do
  shared=$((shared + 1))
  if [[ "$taker" == "$shard" ]]; then mine+=("$id"); fi
done <<<"$shares"
((shared == ${#all[@]})) || fail "$shared of the ${#all[@]} tests are shared out"
(("${#mine[@]}" > 0)) || fail "shard $shard of $count takes none of the ${#all[@]} tests"
echo "shard $shard of $count takes ${#mine[@]} of the ${#all[@]} tests:"
printf '  %s\n' "${mine[@]}"

run_timed() {
  run_tests "$@"
  print_times
}

use_app "$dmg"
restart_finder
icon_style_last run_timed "${mine[@]}"
echo "ok: shard $shard of $count ran its ${#mine[@]} tests"

#!/usr/bin/env bash
# Checks the built app on a macOS runner by starting it and driving it the way
# a person would, with the Swift tests in checks/.
#
# The tests are shared among several runners, which check at the same time:
# each sorts what `swift test list` gives and takes every <count>-th test,
# starting at the <shard>-th, so a new test is always taken by one.
#
# The tests that update Hako need an old one to update, and are run by
# check-update.sh.
#
# usage: check-app.sh <path to the .dmg> <shard, from 1> <count>
set -euo pipefail

dmg="$1"
shard="$2"
count="$3"
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"
mountpoint="$workdir/mount"
mkdir "$mountpoint"
trap 'diskutil eject "$mountpoint" >/dev/null 2>&1 || true' EXIT

[[ "$shard" =~ ^[1-9][0-9]*$ && "$count" =~ ^[1-9][0-9]*$ && "$shard" -le "$count" ]] ||
  fail "the shard is to be from 1 to the count, not $shard of $count"

build_checks
all=()
while IFS= read -r id; do
  if [[ "$id" != *"/Update/"* ]]; then all+=("$id"); fi
done < <(list_tests)
(("${#all[@]}" > 0)) || fail "swift test list lists no tests of the app"
mine=()
for i in "${!all[@]}"; do
  if ((i % count == shard - 1)); then mine+=("${all[$i]}"); fi
done
(("${#mine[@]}" > 0)) || fail "shard $shard of $count takes none of the ${#all[@]} tests"
echo "shard $shard of $count takes ${#mine[@]} of the ${#all[@]} tests:"
printf '  %s\n' "${mine[@]}"

# The checks of the icon style change System Settings, so they run apart,
# after the others of the shard: a check of another suite never sees the Mac
# in their look.
others=()
style=()
for id in "${mine[@]}"; do
  if [[ "$id" == *"/IconStyle/"* ]]; then style+=("$id"); else others+=("$id"); fi
done

diskutil image attach --readOnly --nobrowse --mountPoint "$mountpoint" "$dmg"
export HAKO_APP="$mountpoint/Hako.app"

restart_finder
if (("${#others[@]}" > 0)); then run_tests "${others[@]}"; fi
if (("${#style[@]}" > 0)); then run_tests "${style[@]}"; fi
echo "ok: shard $shard of $count ran its ${#mine[@]} tests"

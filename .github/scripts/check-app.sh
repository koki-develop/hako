#!/usr/bin/env bash
# Checks the built app on a macOS runner by starting it and driving it the way
# a person would, with the Swift tests in checks/.
#
# The tests are shared among several runners, which check at the same time:
# each takes every <count>-th of them, starting at the <shard>-th, in the
# order `swift test list` gives them, so a new test is always taken by one.
#
# usage: check-app.sh <path to the .dmg> <shard, from 1> <count>
#
# A check that fails leaves what the screen and Hako looked like in
# $RUNNER_TEMP/check-evidence (or a temporary folder away from CI), which CI
# keeps.
set -euo pipefail

dmg="$1"
shard="$2"
count="$3"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
checks="$repo/checks"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
evidence="${RUNNER_TEMP:-$workdir}/check-evidence"
mkdir -p "$mountpoint" "$evidence"
trap 'hdiutil detach "$mountpoint" >/dev/null 2>&1 || true' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

[[ "$shard" =~ ^[1-9][0-9]*$ && "$count" =~ ^[1-9][0-9]*$ && "$shard" -le "$count" ]] ||
  fail "the shard is to be from 1 to the count, not $shard of $count"

# The checks are compiled with optimizations: the recording of the screen
# measures every frame as it comes.
swift build --package-path "$checks" -c release --build-tests

list="$(swift test list --package-path "$checks" -c release --skip-build)"
all=()
while IFS= read -r id; do
  if [[ -n "$id" ]]; then all+=("$id"); fi
done < <(LC_ALL=C sort <<<"$list")
(("${#all[@]}" > 0)) || fail "swift test list lists no tests"
mine=()
for i in "${!all[@]}"; do
  if ((i % count == shard - 1)); then mine+=("${all[$i]}"); fi
done
(("${#mine[@]}" > 0)) || fail "shard $shard of $count takes none of the ${#all[@]} tests"
echo "shard $shard of $count takes ${#mine[@]} of the ${#all[@]} tests:"
printf '  %s\n' "${mine[@]}"

# Each test is picked by its identifier, with what a regular expression reads
# as special escaped. Swift Testing matches a filter against the identifier
# followed by "/" and where the test is in its file.
filters=()
for id in "${mine[@]}"; do
  filters+=(--filter "^$(sed -E 's/[][\\.^$|?*+(){}]/\\&/g' <<<"$id")/")
done

# swift test prints what the checks say only when it ends, so they also write
# it to progress.txt as they go, which is kept when a check fails or the step
# runs out of time.
hdiutil attach -nobrowse -readonly -mountpoint "$mountpoint" "$dmg"
output="$workdir/output.txt"
HAKO_APP="$mountpoint/Hako.app" HAKO_CHECKS_PROGRESS="$evidence/progress.txt" \
  swift test --package-path "$checks" -c release --skip-build --no-parallel --attachments-path "$evidence" "${filters[@]}" |
  tee "$output"

# A filter that matched nothing would pass without checking anything.
ran="$(sed -nE 's/.*Test run with ([0-9]+) tests? .*passed.*/\1/p' "$output" | tail -n 1)"
[[ "$ran" == "${#mine[@]}" ]] || fail "shard $shard of $count was to run ${#mine[@]} tests, but ${ran:-none} ran"
echo "ok: shard $shard of $count ran its ${#mine[@]} tests"

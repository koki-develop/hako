#!/usr/bin/env bash
# Measures on a macOS runner what two versions of Hako take of it, and fails when
# the new one takes more of anything. The tests of the suite Load in checks/ do the
# same things in both.
#
# A Mac of CI is never as busy or as fast as another, or as itself an hour before, so
# a number says nothing alone. Both versions are measured on this Mac in turn, and which
# goes first changes from one round to the next. The first round of each does not count,
# as macOS is still busy with a Mac that has just started and an app that is new to it.
# When something is more, all is measured again, and only what is more again counts.
#
# usage: measure-load.sh <the .dmg of the old one> <the .dmg of the new one> <where to write what was measured>
set -euo pipefail

old_dmg="$1"
new_dmg="$2"
measured="$3"
rounds=5
scripts="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=.github/scripts/swift-checks.sh
source "$scripts/swift-checks.sh"

build_checks
tests=()
while IFS= read -r id; do tests+=("$id"); done < <(list_load_tests)
(("${#tests[@]}" > 0)) || fail "there is nothing to measure with"

use_app "$old_dmg"
old="$mountpoint"
new="$workdir/new"
mkdir "$new"
trap 'diskutil eject "$old" >/dev/null 2>&1 || true; diskutil eject "$new" >/dev/null 2>&1 || true' EXIT
diskutil image attach --readOnly --nobrowse --mountPoint "$new" "$new_dmg"

# Puts one of them in the place where the tests start Hako. Both have been there
# before they are measured, so neither is newer to macOS than the other.
put() {
  local from="$old" folder
  if [[ "$1" == new ]]; then from="$new"; fi
  folder="$(dirname "$HAKO_APP")"
  chmod u+w "$folder"
  rm -rf "$HAKO_APP"
  ditto "$from/Hako.app" "$HAKO_APP"
  chmod a-w "$folder"
}

# Runs the tests on one of them, and writes what they measured. A test can fail now
# and then for what has nothing to do with the load, so it goes once more then.
#
# usage: measure <base or new> <pass>
measure() {
  local version="$1" pass="$2" try lines
  put "$version"
  for try in 1 2; do
    if (run_tests "${tests[@]}"); then
      lines="$(sed -nE 's/^load ([a-z]+) ([a-z]+) ([a-z]+) ([0-9.]+)$/\1 \2 \3 \4/p' "$workdir/output.txt")"
      [[ -n "$lines" ]] || fail "the tests measured nothing"
      if ((pass > 0)); then
        jq -Rc --arg version "$version" --argjson pass "$pass" '
          split(" ") | {$pass, $version, scene: .[0], part: .[1], measure: .[2], value: (.[3] | tonumber)}' <<<"$lines" >>"$measured"
      fi
      return
    fi
    echo "try $try of the $version one failed"
  done
  fail "the $version one could not be measured. When what the tests do no longer works in the old one, name a newer version in checks/load-base.txt"
}

# usage: measure_all <pass>
measure_all() {
  local pass="$1" round
  for ((round = 1; round <= rounds; round++)); do
    echo "--- pass $pass, round $round of $rounds"
    if ((round % 2 == 1)); then
      measure base "$pass"
      measure new "$pass"
    else
      measure new "$pass"
      measure base "$pass"
    fi
  done
  "$scripts/compare-load.sh" "$measured" >"$workdir/compared"
}

restart_finder
: >"$measured"
measure base 0
measure new 0
measure_all 1
if grep -q '^more: ' "$workdir/compared"; then
  # Said now too, as the job can run out of time.
  cat "$workdir/compared"
  echo "It is measured again, to see whether that was chance"
  measure_all 2
fi
grep -v '^more: ' "$workdir/compared" | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
if more="$(grep '^more: ' "$workdir/compared")"; then
  echo "$more"
  fail "the new Hako takes more than the old one: $(wc -l <<<"$more" | xargs) numbers"
fi
echo "ok: the new Hako takes no more than the old one"

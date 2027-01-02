#!/usr/bin/env bash
# Runs the tests in checks/ that it is given the names of on a signed app, for
# check-named.yml: as many times as asked, whichever fail, as a test that fails
# now and then says more over several runs.
#
# A name is that of a suite (Hotkey) or of one test (Hotkey/besideSpotlight), as
# in the list a check job of CI prints first. The tests run in the order they
# always do, whatever the order of the names.
#
# usage: check-named.sh <path to the .dmg> <names, with spaces between them> <times>
set -euo pipefail

dmg="$1"
names="$2"
times="$3"
# shellcheck source=.github/scripts/swift-checks.sh
source "$(dirname "$0")/swift-checks.sh"

# HakoChecks.Checks/Hotkey/besideSpotlight(held:) is Hotkey/besideSpotlight(held:).
short() {
  local id="${1#HakoChecks.}"
  echo "${id#Checks/}"
}

# Whether a name is that of a test, or of a suite it is in.
names_it() {
  local name id
  name="$(short "$1")"
  id="$(short "$2")"
  [[ "$id" == "$name" || "$id" == "$name("* || "$id" == "$name/"* ]]
}

build_checks
all=()
while IFS= read -r id; do all+=("$id"); done < <(list_app_tests)
(("${#all[@]}" > 0)) || fail "swift test list lists no tests of the app"

read -r -d '' -a asked <<<"$names" || true
for name in "${asked[@]}"; do
  known=false
  for id in "${all[@]}"; do
    if names_it "$name" "$id"; then known=true && break; fi
  done
  if [[ "$known" == false ]]; then
    echo "FAILED: no check is named $name. These are the checks:" >&2
    for id in "${all[@]}"; do short "${id%%(*}"; done | sed 's/^/  /' >&2
    exit 1
  fi
done
mine=()
for id in "${all[@]}"; do
  for name in "${asked[@]}"; do
    if names_it "$name" "$id"; then mine+=("$id") && break; fi
  done
done
echo "to run ${#mine[@]} of the ${#all[@]} tests, in $times rounds:"
printf '  %s\n' "${mine[@]}"

# Runs the tests named as many times as asked. What a run that fails leaves is
# kept in a folder of its own.
kept="$evidence"
results=()
failed=0
run_rounds() {
  local round verdict suite=""
  if changes_icon_style "$1"; then suite="IconStyle"; fi
  for ((round = 1; round <= times; round++)); do
    evidence="$kept/${suite:+$suite-}round-$round"
    mkdir "$evidence"
    if (run_tests "$@"); then
      verdict=passed
      rm -r "$evidence"
    else
      verdict=failed
      failed=$((failed + 1))
    fi
    results+=("${suite:+$suite }round $round of $times: $verdict")
    # Now too, as the time may be over before the last round is.
    echo "${results[${#results[@]} - 1]}"
  done
}

use_app "$dmg"
restart_finder
if [[ "$names" == *Probe/ways* ]]; then
  sudo sh -c 'dtrace -s probe/ext.d >/tmp/ext.out 2>/tmp/ext.err' &
  sleep 8
fi
icon_style_last run_rounds "${mine[@]}"
if [[ "$names" == *Probe/ways* ]]; then
  sudo pkill -INT dtrace || true
  sleep 3
  echo "=== asked for, an app or by Hako"
  grep -E '\.app[]/]|[0-9] hako ' /tmp/ext.out | grep -v UserClient | head -n 300
  echo "=== all: $(wc -l </tmp/ext.out)"
  sort /tmp/ext.err | uniq -c | head -5
fi
echo
printf '%s\n' "${results[@]}"
((failed == 0)) || fail "$failed of ${#results[@]} rounds failed"
echo "ok: every round passed"

#!/usr/bin/env bash
# Checks what check-named.sh runs for the names it is given, and what it says
# when a run fails: a check left out without a word, or a run that failed and
# passes, would say that a change works when it does not. It also checks what
# check-named-inputs.sh stops before a Mac is asked for.
#
# The tools of macOS are stand-ins here (swift-stand-ins.sh), so it runs
# anywhere.
#
# usage: check-named-checks.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
export WORKDIR="$workdir" TMPDIR="$workdir" RUNNER_TEMP="$workdir" PATH="$workdir/bin:$PATH"

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}
# shellcheck source=.github/scripts/swift-stand-ins.sh
source "$scripts/swift-stand-ins.sh"

# With names that begin or end like another.
cat >"$workdir/tests" <<'TESTS'
HakoChecks.Checks/Hotkey/besideSpotlight(held:)
HakoChecks.Checks/Hotkey/changes()
HakoChecks.Checks/IconStyle/style()
HakoChecks.Checks/IconStyle/startInDark()
HakoChecks.Checks/Reopen/reopen(_:)
HakoChecks.Checks/Reopen/reopenSeeThrough()
HakoChecks.ReopenVerdictTests/noTextYet()
HakoChecks.Checks/ShowAndHide/start()
HakoChecks.Checks/ShowAndHide/startAtLogin()
HakoChecks.Checks/Update/byItself()
HakoChecks.Checks/Load/launcher()
TESTS

named() {
  : >"$workdir/ran"
  rm -rf "$workdir/check-evidence"
  "$scripts/check-named.sh" Hako.dmg "$@" >"$workdir/output" 2>&1
}

# usage: expect_runs <names> <times> <the tests of each run, in order, as in: a b / c>
# The tests are named without "HakoChecks.".
expect_runs() {
  local names="$1" times="$2" expected="$3" ran
  named "$names" "$times" || fail "\"$names\" fails"
  # The tests of a run are listed in another order each time.
  ran="$(awk '/^run$/ { run++; next } { print run, $0 }' "$workdir/ran" | LC_ALL=C sort -k1,1n -k2 |
    awk '$1 != run { printf "%s", (run ? " / " : ""); run = $1; space = "" }
         { sub(/^HakoChecks\./, "", $2); printf "%s%s", space, $2; space = " " }')"
  [[ "$ran" == "$expected" ]] || fail "\"$names\" $times times runs: $ran
  and not: $expected"
}

expect_runs Reopen 1 "Checks/Reopen/reopen(_:) Checks/Reopen/reopenSeeThrough()"
expect_runs ReopenVerdictTests 1 "ReopenVerdictTests/noTextYet()"
expect_runs ShowAndHide/start 1 "Checks/ShowAndHide/start()"
expect_runs "HakoChecks.Checks/Hotkey/besideSpotlight(held:)" 1 "Checks/Hotkey/besideSpotlight(held:)"
expect_runs $'Reopen/reopen\n  Hotkey/changes ' 1 "Checks/Hotkey/changes() Checks/Reopen/reopen(_:)"
expect_runs "Hotkey Hotkey/changes Hotkey" 1 "Checks/Hotkey/besideSpotlight(held:) Checks/Hotkey/changes()"
expect_runs "IconStyle/style Hotkey/changes" 2 \
  "Checks/Hotkey/changes() / Checks/Hotkey/changes() / Checks/IconStyle/style() / Checks/IconStyle/style()"

# usage: expect_refused <names> <what it is to say>
expect_refused() {
  if named "$1" 1; then fail "\"$1\" passes"; fi
  grep -qF -- "$2" "$workdir/output" || fail "\"$1\" fails without saying: $2"
  [[ ! -s "$workdir/ran" ]] || fail "\"$1\" runs tests before it fails"
}
for name in Hotkey/besideSpotlite Hot Hotkey/change '*' 'Hotkey/.*' Checks Update/byItself Load; do
  expect_refused "Hotkey/changes $name" "FAILED: no check is named $name."
done
grep -qx '  Hotkey/besideSpotlight' "$workdir/output" || fail "a wrong name does not get the list of the names"
if grep -qE '(Update|Load)/' <(sed 1,/FAILED/d "$workdir/output"); then fail "the list has tests of Update or Load, which it does not run"; fi

# The runs after one that fails still run, and it fails.
# usage: expect_results <verdicts> <names> <times> <the last lines it prints>
expect_results() {
  local last
  if VERDICT="$1" named "$2" "$3"; then fail "runs that end as \"$1\" pass"; fi
  last="$(tail -n "$(wc -l <<<"$4")" "$workdir/output")"
  [[ "$last" == "$4" ]] || fail "runs that end as \"$1\" do not end with: $4"
}
expect_results "passed failed passed" Hotkey 3 "round 1 of 3: passed
round 2 of 3: failed
round 3 of 3: passed
FAILED: 1 of 3 rounds failed"
[[ "$(cd "$workdir/check-evidence" && find . -type f | LC_ALL=C sort)" == ./round-2/screen.png ]] ||
  fail "what is kept is not that of the run that failed alone: $(find "$workdir/check-evidence")"
expect_results "failed passed" "Hotkey IconStyle" 1 "round 1 of 1: failed
IconStyle round 1 of 1: passed
FAILED: 1 of 2 rounds failed"
expect_results "passed failed" "Hotkey IconStyle" 1 "round 1 of 1: passed
IconStyle round 1 of 1: failed
FAILED: 1 of 2 rounds failed"
[[ -f "$workdir/check-evidence/IconStyle-round-1/screen.png" ]] || fail "the picture of a run of IconStyle is not kept"
expect_results crashed Hotkey 1 "round 1 of 1: failed
FAILED: 1 of 1 rounds failed"
if MISSED=1 named Hotkey 1; then fail "it passes when a test it was to run does not run"; fi

# Stopped when the time is over, the log has the runs until then, and the test
# that never ended.
: >"$workdir/ran"
rm -rf "$workdir/check-evidence"
if VERDICT="passed failed hangs" timeout 5 "$scripts/check-named.sh" Hako.dmg Hotkey 3 >"$workdir/output" 2>&1; then
  fail "a run that never ends passes"
fi
[[ "$(grep '^round' "$workdir/output")" == $'round 1 of 3: passed\nround 2 of 3: failed' ]] ||
  fail "the runs before the time was over are not in the log"
[[ "$(grep '^Test ' "$workdir/output" | tail -n 1)" == *" started." ]] ||
  fail "the test that never ended is not the last one in the log"

inputs() {
  "$scripts/check-named-inputs.sh" "$@" >"$workdir/output" 2>&1
}
for macos in 26 27; do
  inputs "Hotkey/besideSpotlight Settings" 3 "$macos" || fail "macOS $macos is refused"
done
inputs UpdateSettings 99 26 || fail "a name that begins like Update is refused"
# usage: expect_stopped <checks> <times> <macos>
expect_stopped() {
  if inputs "$@"; then fail "\"$1\" $2 times on macOS $3 is not stopped"; fi
  grep -q '^FAILED: ' "$workdir/output" || fail "\"$1\" $2 times on macOS $3 is stopped without a word"
}
for names in '' ' ' $'\n' Update "Hotkey Update/byItself" 'HakoChecks.Checks/Update/byItself()' Load/launcher; do
  expect_stopped "$names" 1 26
done
for times in '' 0 -1 1.5 three '1 2' 100 9999999999999999999; do expect_stopped Hotkey "$times" 26; done
for macos in '' 15 28 latest; do expect_stopped Hotkey 1 "$macos"; done

echo "ok: check-named.sh runs the checks it is given the names of, and says which runs failed"

#!/usr/bin/env bash
# Checks that check-app.sh, run once for each Mac, has every test of the app run
# on one of them and on one alone, and leaves those of the suite Update to
# check-update.sh. Each Mac works out the shares by itself and runs only its own,
# so if these came out different, a test could run twice or not at all and no Mac
# would notice.
#
# The tools of macOS that check-app.sh uses are stand-ins here
# (swift-stand-ins.sh), so it runs anywhere.
#
# Then it checks that record-times.sh reads the times of the tests from what
# check-app.sh wrote.
#
# usage: check-shards.sh
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
export WORKDIR="$workdir" TMPDIR="$workdir" RUNNER_TEMP="$workdir" PATH="$workdir/bin:$PATH"

# The scripts run from a copy, which has times of its own.
scripts="$workdir/repository/.github/scripts"
times="$workdir/repository/checks/times.json"
mkdir -p "$scripts" "$(dirname "$times")"
cp "$root"/.github/scripts/{check-app,record-times,swift-checks}.sh "$scripts"

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' "$workdir/output" >&2
  exit 1
}

# shellcheck source=.github/scripts/swift-stand-ins.sh
source "$root/.github/scripts/swift-stand-ins.sh"
# What GitHub answers is in a file for each path, with its query left out. It ends
# in .answer, as a path can go on from another one.
cat >"$workdir/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
answer="$WORKDIR/github/${2%%\?*}.answer"
if [[ "${3:-}" == --jq ]]; then jq -r "$4" "$answer"; else cat "$answer"; fi
GH
chmod +x "$workdir/bin/gh"

check_app() {
  "$scripts/check-app.sh" Hako.dmg "$@" >"$workdir/output" 2>&1
}

# Runs the tests on 1, 2, 3 and 5 Macs, and checks that each runs once.
expect_each_once() {
  local what="$1" expected ran count shard
  expected="$(grep -v '/Update/' "$workdir/tests" | LC_ALL=C sort)"
  for count in 1 2 3 5; do
    : >"$workdir/ran"
    for ((shard = 1; shard <= count; shard++)); do
      check_app "$shard" "$count" || fail "shard $shard of $count fails with $what"
    done
    ran="$(grep -v '^run$' "$workdir/ran" | LC_ALL=C sort)"
    diff <(echo "$expected") <(echo "$ran") >"$workdir/output" ||
      fail "$count Macs do not run each test once with $what (< is to run, > ran)"
  done
}

# Checks which tests the first of two Macs takes. The names are those of the
# tests of the suite Shared.
expect_first_of_two() {
  local expected ran
  expected="$(printf 'HakoChecks.Checks/Shared/%s()\n' "$@")"
  : >"$workdir/ran"
  check_app 1 2 || fail "shard 1 of 2 fails"
  ran="$(grep -v '^run$' "$workdir/ran" | LC_ALL=C sort)"
  diff <(echo "$expected") <(echo "$ran") >"$workdir/output" ||
    fail "the first of two Macs does not take the tests it is to (< is to, > does)"
}

# The tests of Hako and their times, with two that are gone since the times
# were recorded and three that are new.
cp "$root/checks/times.json" "$times"
jq -r 'keys[]' "$times" >"$workdir/tests"
echo 'HakoChecks.Checks/Update/byItself()' >>"$workdir/tests"
expect_each_once "the times of Hako"
sed '2d;5d' "$workdir/tests" >"$workdir/fewer"
mv "$workdir/fewer" "$workdir/tests"
printf 'HakoChecks.Checks/New/%s()\n' one two three >>"$workdir/tests"
expect_each_once "tests that are gone and new ones"

# With names that begin or end like another, and with what a regular expression
# reads as special.
cat >"$workdir/tests" <<'TESTS'
HakoChecks.Checks/Settings/opens(_:)
HakoChecks.Checks/Glass/readable(_:)
HakoChecks.Checks/IconStyle/style()
HakoChecks.Checks/Update/byItself()
HakoChecks.Checks/Settings/readable(_:)
HakoChecks.VerdictTests/inOrder()
HakoChecks.Checks/IconStyle/styleOnceDark()
HakoChecks.Checks/ShowAndHide/start()
HakoChecks.Checks/ShowAndHide/startAtLogin()
HakoChecks.Checks/Update/fromTheMenuBar()
HakoChecks.Checks/UpdateSettings/opens(_:)
TESTS
expect_each_once "tests of no known time"

# With the checks another Mac built, a Mac is to build none itself, and to fail
# when it cannot have them.
mkdir "$workdir/.build"
echo built >"$workdir/.build/kept"
tar -czf "$workdir/built.tar.gz" -C "$workdir" .build
rm -f "$workdir/builds"
HAKO_CHECKS_BUILT="$workdir/built.tar.gz" check_app 1 1 || fail "a Mac with the checks of another fails"
[[ ! -e "$workdir/builds" ]] || fail "a Mac with the checks of another builds them"
[[ "$(<"$workdir/repository/checks/.build/kept")" == built ]] || fail "a Mac does not have the checks of another"
if HAKO_CHECKS_BUILT="$workdir/none.tar.gz" check_app 1 1; then fail "a Mac without the checks of another passes"; fi
check_app 1 1 || fail "a Mac on its own fails"
[[ -e "$workdir/builds" ]] || fail "a Mac on its own does not build the checks"

# A Mac is to fail when the tests do, and when fewer run than it took.
if VERDICT=failed check_app 1 1; then fail "a Mac on which the tests fail passes"; fi
if MISSED=1 check_app 1 1; then fail "a Mac on which a test it took does not run passes"; fi

# The longest first, each to the Mac with the least so far: 90 + 20 + 10 and
# 80 + 30 seconds.
printf 'HakoChecks.Checks/Shared/%s()\n' a b c d e >"$workdir/tests"
cat >"$times" <<'JSON'
{
  "HakoChecks.Checks/Shared/a()": 10,
  "HakoChecks.Checks/Shared/b()": 90,
  "HakoChecks.Checks/Shared/c()": 30,
  "HakoChecks.Checks/Shared/d()": 80,
  "HakoChecks.Checks/Shared/e()": 20
}
JSON
expect_first_of_two a b e

# A test of no known time counts as the average, 60 seconds here: it goes with
# the other of 60, and the one of 20 with that of 100.
printf 'HakoChecks.Checks/Shared/%s()\n' a b c new >"$workdir/tests"
cat >"$times" <<'JSON'
{
  "HakoChecks.Checks/Shared/a()": 100,
  "HakoChecks.Checks/Shared/b()": 60,
  "HakoChecks.Checks/Shared/c()": 20
}
JSON
expect_first_of_two a c

# Without times it can read, a Mac is to fail rather than run a part of its
# tests.
cp "$times" "$workdir/good.json"
for bad in '' '{}' '[]' '{"HakoChecks.Checks/Shared/a()": 100,' '{"HakoChecks.Checks/Shared/a()": "100"}' '{"HakoChecks.Checks/Shared/a()": null}'; do
  printf '%s' "$bad" >"$times"
  if check_app 1 1; then fail "a Mac passes with these times: $bad"; fi
done
rm "$times"
if check_app 1 1; then fail "a Mac passes without times"; fi
cp "$workdir/good.json" "$times"
# A jq that loses the last of the tests.
cat >"$workdir/bin/jq" <<JQ
#!/usr/bin/env bash
"$(command -v jq)" "\$@" | sed '\$d'
JQ
chmod +x "$workdir/bin/jq"
if check_app 1 1; then fail "a Mac passes when no Mac takes one of the tests"; fi
rm "$workdir/bin/jq"
hash -r

# Six runs of main, the newest first, each checked by two Macs, and between them
# one that skipped the checks of the app, and one from before the times
# were written. "gone" ran in all but the newest, and "new" in the newest two.
github="$workdir/github/repos/{owner}/{repo}/actions"
mkdir -p "$github/runs" "$github/jobs" "$github"/workflows/{ci,daily,release}.yml
add_run() {
  local run="$1" conclusion="$2" shard
  mkdir -p "$github/runs/$run"
  jq -n --argjson run "$run" --arg conclusion "$conclusion" '{jobs: [
    {id: ($run * 10), name: "verify / check-update", conclusion: "success"},
    ({id: ($run * 10 + 1), name: "verify / check (1/2)"}, {id: ($run * 10 + 2), name: "verify / check (2/2)"} | .conclusion = $conclusion)
  ]}' >"$github/runs/$run/jobs.answer"
  for shard in 0 1 2; do
    mkdir -p "$github/jobs/$run$shard"
    echo "2026-12-23T01:45:16.1162150Z took 999.0 HakoChecks.Checks/Update/byItself()" >"$github/jobs/$run$shard/logs.answer"
  done
}
write_logs() {
  local run="$1" shard
  shift
  printf 'HakoChecks.Checks/%s()\n' "$@" >"$workdir/tests"
  for shard in 1 2; do
    check_app "$shard" 2 || fail "shard $shard of 2 fails"
    sed 's/^/2026-12-23T01:45:16.1162150Z /' "$workdir/output" >"$github/jobs/$run$shard/logs.answer"
  done
}
add_run 8 success
TOOK=30.4 write_logs 8 Shared/a IconStyle/style Shared/new
add_run 7 skipped
add_run 6 success
TOOK=10 write_logs 6 Shared/a IconStyle/style Shared/gone Shared/new
add_run 5 success
TOOK=0.000118 write_logs 5 Shared/a IconStyle/style Shared/gone
add_run 4 success
echo "2026-12-23T01:45:16.1162150Z ok: the log of a run before the times" | tee "$github/jobs/41/logs.answer" >"$github/jobs/42/logs.answer"
add_run 3 success
TOOK=50 write_logs 3 Shared/a IconStyle/style Shared/gone
add_run 2 success
TOOK=40 write_logs 2 Shared/a IconStyle/style Shared/gone
add_run 1 success
TOOK=900 write_logs 1 Shared/a IconStyle/style Shared/gone

# The runs are of the three workflows in turn, so the newest five are found only
# by when each started.
list_runs() {
  local workflows=(ci daily release) turn
  for turn in 0 1 2; do
    printf '%s\n' "$@" | jq -n --argjson turn "$turn" '{workflow_runs: [
      inputs | select(. % 3 == $turn) | {id: ., created_at: "2026-12-23T0\(.):00:00Z"}
    ]}' >"$github/workflows/${workflows[turn]}.yml/runs.answer"
  done
}
record_times() {
  "$scripts/record-times.sh" >"$workdir/output" 2>&1
}

list_runs 8 7 6 5 4 3 2 1
record_times || fail "the times are not recorded"
diff - "$times" >"$workdir/output" <<'JSON' || fail "the times recorded are not those of the runs (< is to be, > is)"
{
  "HakoChecks.Checks/IconStyle/style()": 30,
  "HakoChecks.Checks/Shared/a()": 30,
  "HakoChecks.Checks/Shared/new()": 20
}
JSON

# Without five runs that have times, or a log, the times stay as they are.
cp "$times" "$workdir/good.json"
list_runs 8 7 6 5 4 3
if record_times; then fail "the times are recorded from four runs"; fi
cmp -s "$times" "$workdir/good.json" || fail "the times changed without enough runs"
list_runs 8 7 6 5 4 3 2 1
mv "$github/jobs/32/logs.answer" "$workdir/kept"
if record_times; then fail "the times are recorded without one of the logs"; fi
cmp -s "$times" "$workdir/good.json" || fail "the times changed without one of the logs"
mv "$workdir/kept" "$github/jobs/32/logs.answer"
# The other two have five runs with times without it.
rm "$github/workflows/daily.yml/runs.answer"
if record_times; then fail "the times are recorded without the runs of a workflow"; fi
cmp -s "$times" "$workdir/good.json" || fail "the times changed without the runs of a workflow"

echo "ok: the Macs that share the checks of the app run each test once, and their times are recorded"

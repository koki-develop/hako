#!/usr/bin/env bash
# Checks that check-app.sh, run once for each Mac, has every test of the app run
# on one of them and on one alone, and leaves those of the suites Update and Load
# to check-update.sh and measure-load.sh. Each Mac works out the shares by itself and
# runs only its own, so if these came out different, a test could run twice or not at
# all and no Mac would notice.
#
# The tools of macOS that check-app.sh uses are stand-ins here
# (swift-stand-ins.sh), so it runs anywhere.
#
# Then it checks that record-times.sh reads the times of the tests from what
# check-app.sh wrote, in the runs that checked what is on main.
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
# Answers `gh api` with the file of the request, through the --jq it was given.
# The file has the name of the path in $WORKDIR/github, with .json after it, as a
# path can go on from another one, and that of the runs of a commit has the name of
# the commit. As GitHub does, it gives the runs that passed when asked for them, and
# the jobs of the last attempt unless asked for all.
cat >"$workdir/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
path="${2#'repos/{owner}/{repo}/'}"
query="${path#"${path%%\?*}"}&"
answer="$WORKDIR/github/${path%%\?*}"
if [[ "$path" == */logs ]]; then exec cat "$answer"; fi
case "$path" in
actions/runs\?*)
  head="${query#*head_sha=}"
  if [[ "$query" == *status=success* ]]; then conclusion=success; else conclusion=; fi
  jq --arg conclusion "$conclusion" '.workflow_runs |= map(select($conclusion == "" or .conclusion == $conclusion))' "$answer/of-${head%%&*}.json"
  ;;
*/jobs*)
  if [[ "$query" == *filter=all* ]]; then all=true; else all=false; fi
  jq --argjson all "$all" '(.jobs | map(.run_attempt) | max) as $last | .jobs |= map(select($all or .run_attempt == $last))' "$answer.json"
  ;;
*) cat "$answer.json" ;;
esac | jq -r "$4"
GH
chmod +x "$workdir/bin/gh"

check_app() {
  "$scripts/check-app.sh" Hako.dmg "$@" >"$workdir/output" 2>&1
}

# Runs the tests on 1, 2, 4 and 5 Macs, and checks that each runs once.
expect_each_once() {
  local what="$1" expected ran count shard
  expected="$(grep -vE '/(Update|Load)/' "$workdir/tests" | LC_ALL=C sort)"
  for count in 1 2 4 5; do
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
printf 'HakoChecks.Checks/%s()\n' Update/byItself Load/launcher >>"$workdir/tests"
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

github="$workdir/github"
mkdir -p "$github"/{actions/runs,git/commits}

# usage: commit <commit> <its files> [<the last commit of the pull request merged as it>]
# Each is newer on main than those before it.
commit() {
  local head
  jq -n --arg sha "$1" --arg tree "$2" '{$sha, commit: {tree: {sha: $tree}}}' >>"$workdir/commits"
  jq -s reverse "$workdir/commits" >"$github/commits.json"
  mkdir -p "$github/commits/$1"
  jq -n --arg head "${3:-}" '[{head: {sha: $head}} | select($head != "")]' >"$github/commits/$1/pulls.json"
  for head in "$1" ${3:+"$3"}; do jq -n '{workflow_runs: []}' >"$github/actions/runs/of-$head.json"; done
}

# usage: run <id> <commit it is of> <commit it checked> <the files of that> [<its conclusion>]
# One with a higher number started later.
run() {
  local runs="$github/actions/runs/of-$2.json"
  jq --argjson id "$1" --arg checked "$3" --arg conclusion "${5:-success}" '.workflow_runs = [{
    $id, $conclusion, html_url: "https://github.com/run/\($id)",
    referenced_workflows: ["_app.yml", "_verify.yml"] | map({path: "koki-develop/hako/.github/workflows/\(.)@\($checked)", sha: $checked})
  }] + .workflow_runs' "$runs" >"$workdir/runs"
  mv "$workdir/runs" "$runs"
  jq -n --arg tree "$4" '{tree: {sha: $tree}}' >"$github/git/commits/$3.json"
}

# Has two Macs check the app in an attempt of a run, and write that each of the
# tests took the seconds given.
#
# usage: attempt <run> <attempt> <conclusion on each Mac> <seconds> <tests>...
attempt() {
  local run="$1" number="$2" conclusion="$3" seconds="$4" shard log
  shift 4
  mkdir -p "$github/actions/runs/$run"
  for shard in 0 1 2; do
    jq -n --arg id "$run-$number-$shard" --argjson attempt "$number" --arg shard "$shard" --arg conclusion "$conclusion" '{
      $id, run_attempt: $attempt,
      name: (if $shard == "0" then "verify / check-update" else "verify / check (\($shard)/2)" end),
      conclusion: ("success \($conclusion)" / " ")[$shard | tonumber]
    }' >>"$workdir/jobs-$run"
    log="$github/actions/jobs/$run-$number-$shard/logs"
    mkdir -p "$(dirname "$log")"
    if ((shard == 0)); then
      echo "took 999.0 HakoChecks.Checks/Update/byItself()"
    else
      printf 'HakoChecks.Checks/%s()\n' "$@" >"$workdir/tests"
      TOOK="$seconds" check_app "$shard" 2 || fail "shard $shard of 2 fails"
      cat "$workdir/output"
    fi | sed 's/^/2026-12-23T01:45:16.1162150Z /' >"$log"
  done
  jq -s '{jobs: .}' "$workdir/jobs-$run" >"$github/actions/runs/$run/jobs.json"
}

record_times() {
  "$scripts/record-times.sh" >"$workdir/output" 2>&1
}

# Main, from its oldest commit here to its newest, which adds "new" and has
# "gone" no more.
commit c1 files-1
run 10 c1 c1 files-1
attempt 10 1 "success success" 900 Shared/a IconStyle/style Shared/gone
# A pull request in which a Mac failed at the icon style, after its other tests,
# and passed when it was run again.
commit c2 files-2 head-2
run 20 head-2 merge-20 files-2
attempt 20 1 "success failure" 900 Shared/a IconStyle/style Shared/gone
attempt 20 2 "success success" 0.000118 Shared/a IconStyle/style Shared/gone
# Its times are not written, as in the runs before there were any.
commit c3 files-3
run 30 c3 c3 files-3
attempt 30 1 "success success" 900 Shared/a IconStyle/style Shared/gone
echo "2026-12-23T01:45:16.1162150Z ok: a log without times" | tee "$github"/actions/jobs/30-1-{1,2}/logs >/dev/null
# A pull request that was checked before main moved on too, and failed once. Main
# checked it again only the next morning, when the run of the next one was over.
commit c4 files-4 head-4
run 40 head-4 merge-40 files-other
attempt 40 1 "success success" 900 Shared/a IconStyle/style Shared/gone
run 41 head-4 merge-41 files-4 failure
attempt 41 1 "success failure" 900 Shared/a IconStyle/style Shared/gone
run 42 head-4 merge-42 files-4
attempt 42 1 "success success" 40 Shared/a IconStyle/style Shared/gone
run 43 c4 c4 files-4
attempt 43 1 "skipped skipped" 900 Shared/a IconStyle/style Shared/gone
run 60 c4 c4 files-4
attempt 60 1 "success success" 50 Shared/a IconStyle/style Shared/gone
# Two that were checked together, in the pull request on top of the other.
commit c5 files-5 head-5
run 44 head-5 merge-44 files-5
attempt 44 1 "skipped skipped" 900 Shared/a IconStyle/style Shared/gone
commit c6 files-6 head-6
run 50 head-6 merge-50 files-6
attempt 50 1 "success success" 30.4 Shared/a IconStyle/style Shared/new
run 51 c6 c6 files-6
attempt 51 1 "success success" 10 Shared/a IconStyle/style Shared/new

# Checks which runs the times are of, and the times.
expect_times() {
  record_times || fail "the times are not recorded $1"
  grep -o 'https://.*' "$workdir/output" >"$workdir/used"
  printf 'https://github.com/run/%s\n' 51 50 60 42 20 | diff - "$workdir/used" >"$workdir/output" ||
    fail "the times are not those of the runs they are to be of $1 (< is to be, > is)"
  diff - "$times" >"$workdir/output" <<'JSON' || fail "the times recorded are not those of the runs $1 (< is to be, > is)"
{
  "HakoChecks.Checks/IconStyle/style()": 30,
  "HakoChecks.Checks/Shared/a()": 30,
  "HakoChecks.Checks/Shared/new()": 20
}
JSON
}
expect_times "from what check-app.sh writes"

# What the tests say can be around the times and between them, and the times in
# another order.
for log in "$github"/actions/jobs/*-[12]/logs; do
  sed '1!G;h;$!d' "$log" | sed 'p;s/ .*/ ok: Hako took over from an older one/;p;s/ .*/ ✔ Test start() passed after 14.120 seconds./' >"$workdir/streamed"
  mv "$workdir/streamed" "$log"
done
rm "$times"
expect_times "from a log with more in it"

# Without five runs that have times, or without an answer of GitHub, the times
# stay as they are.
cp "$times" "$workdir/good.json"
expect_kept() {
  if record_times; then fail "the times are recorded $1"; fi
  cmp -s "$times" "$workdir/good.json" || fail "the times changed $1"
}
jq '.[:-2]' "$github/commits.json" >"$workdir/fewer"
mv "$github/commits.json" "$workdir/kept"
mv "$workdir/fewer" "$github/commits.json"
expect_kept "from four runs"
mv "$workdir/kept" "$github/commits.json"
for missing in commits.json commits/c4/pulls.json actions/runs/of-head-4.json git/commits/merge-40.json actions/runs/42/jobs.json actions/jobs/20-2-2/logs; do
  mv "$github/$missing" "$workdir/kept"
  expect_kept "without $missing"
  mv "$workdir/kept" "$github/$missing"
done

echo "ok: the Macs that share the checks of the app run each test once, and their times are recorded"

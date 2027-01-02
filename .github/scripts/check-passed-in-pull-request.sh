#!/usr/bin/env bash
# Checks for which commits of main passed-in-pull-request.sh says that CI
# passed in the pull request, with a gh that answers from the files below and a
# repository made here. A commit it says so of by mistake reaches main without the
# app being checked.
#
# usage: check-passed-in-pull-request.sh
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/passed-in-pull-request.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako
# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

fail() {
  echo "FAILED: $1" >&2
  sed 's/^/  /' output >&2
  exit 1
}

mkdir bin
cat >bin/gh <<'GH'
#!/usr/bin/env bash
# Answers `gh api` with the file of the request, through the --jq it was given.
# As GitHub does, it gives the runs of the branch and of the event asked for,
# the jobs of the last attempt unless asked for all, and 30 of them or as many
# as asked for: the rest only with --paginate.
set -euo pipefail
cd "$(dirname "$0")/.."
size=30
while (($# > 0)); do
  case "$1" in
  --jq) filter="$2" && shift ;;
  --paginate) paginate=true ;;
  -X) shift ;;
  -f | -F)
    case "$2" in
    branch=*) branch="${2#*=}" ;;
    event=*) event="${2#*=}" ;;
    per_page=*) size="${2#*=}" ;;
    esac
    shift
    ;;
  repos/*) path="$1" ;;
  esac
  shift
done
if [[ "$path" =~ per_page=([0-9]+) ]]; then size="${BASH_REMATCH[1]}"; fi
if [[ "${paginate:-}" == true ]]; then size=1000; fi
path="${path#repos/koki-develop/hako/}"
case "$path" in
commits/*/pulls) file=pulls.json ;;
actions/workflows/ci.yml/runs) file=runs.json ;;
actions/runs/*/jobs*) file="jobs-$(cut -d/ -f3 <<<"$path").json" ;;
*) echo "gh: no answer for $path" >&2 && exit 1 ;;
esac
if [[ ! -e "$file" ]]; then echo "gh: no answer for $path" >&2 && exit 1; fi
case "$file" in
runs.json)
  jq --arg branch "${branch:-}" --arg event "${event:-}" --argjson size "$size" \
    '.workflow_runs |= ([.[] | select(.head_branch == $branch and .event == $event)] | .[:$size])' "$file"
  ;;
jobs-*)
  if [[ "$path" == *filter=all* ]]; then all=true; else all=false; fi
  jq --argjson all "$all" --argjson size "$size" \
    '(.jobs | map(.run_attempt) | max) as $last | .jobs |= ([.[] | select($all or .run_attempt == $last)] | .[:$size])' "$file"
  ;;
*) cat "$file" ;;
esac | jq -r "$filter"
GH
chmod +x bin/gh

# The jobs of a run of CI on a pull request that is ready for review.
names=(decide "verify / lint" "verify / swift-format" "verify / app / build" "verify / app / build-old" "verify / build-checks" "verify / test"
  "verify / app / sign" "verify / package" "verify / check (1/4)" "verify / check (2/4)" "verify / check (3/4)" "verify / check (4/4)" "verify / check-update" report)

# usage: attempt <run> <attempt> <conclusion of each job, the last for the rest too>...
attempt() {
  local run="$1" number="$2" name conclusion
  shift 2
  for name in "${names[@]}"; do
    conclusion="$1"
    if (($# > 1)); then shift; fi
    jq -n --arg name "$name" --arg conclusion "$conclusion" --argjson attempt "$number" \
      '{$name, run_attempt: $attempt, conclusion: (if $conclusion == "none" then null else $conclusion end)}'
  done >>"jobs-$run"
  jq -s '{jobs: .}' "jobs-$run" >"jobs-$run.json"
}

# usage: run <id> <what it checked> <its conclusion> [<pull request> [<event>]]
run() {
  jq -n --argjson id "$1" --arg checked "$2" --arg conclusion "$3" --arg pull "${4:-7}" --arg event "${5:-pull_request}" '{
    $id, $event, head_branch: "claude/feature", html_url: "https://github.com/run/\($id)",
    conclusion: (if $conclusion == "none" then null else $conclusion end),
    referenced_workflows: [{path: "koki-develop/hako/.github/workflows/_verify.yml", sha: $checked, ref: "refs/pull/\($pull)/merge"}]
  }' >>runs
  jq -s '{workflow_runs: .}' runs >runs.json
}

# What GitHub has. It gives a commit by its SHA, also one that is on no branch, as
# those that CI checks a pull request on are not once it is merged.
git init --quiet github
git -C github config uploadpack.allowAnySHA1InWant true
git -C github config user.name check
git -C github config user.email check@example.com
mkdir -p github/{src,site,checks/Tests,.github/scripts,.github/workflows}
for file in README.md src/main.ts src/old.ts site/index.html checks/Tests/Hotkey.swift package.json \
  .github/scripts/{check-load,compare-load,check-app}.sh .github/workflows/{load,ci,_verify}.yml; do echo old >"github/$file"; done
git -C github add --all
git -C github commit --quiet --message merged
merged="$(git -C github rev-parse HEAD)"
git clone --quiet "file://$workdir/github" repository

# Makes a commit that is on no branch, from what is merged.
# usage: commit <command that changes the files>
commit() {
  git -C github checkout --quiet --detach "$merged"
  (cd github && bash -c "$1" >/dev/null)
  git -C github add --all
  git -C github commit --quiet --allow-empty --message "$1"
  git -C github rev-parse HEAD
  git -C github checkout --quiet -
}
same="$(commit true)"
same_too="$(commit :)"
other="$(commit 'echo new >src/main.ts')"

# Every case starts from a pull request merged as the commit $merged, whose files
# are those of the commits $same and $same_too, but not of $other.
start() {
  rm -f runs ./*.json jobs-*
  jq -n --arg merged "$merged" '[{number: 7, merge_commit_sha: $merged, head: {ref: "claude/feature"}}]' >pulls.json
  jq -n '{workflow_runs: []}' >runs.json
}

expect_passed() {
  (cd repository && "$script" "$merged") >output 2>&1 || fail "$1 does not count as passed"
  grep -qF "https://github.com/run/$2." output || fail "$1 does not name run $2, which passed"
}
# usage: expect_not <what> <a part of the reason>
expect_not() {
  if (cd repository && "$script" "$merged") >output 2>&1; then fail "$1 counts as passed"; fi
  grep -qF "$2" output || fail "$1 is not said to be the reason"
}

start
run 1 "$same" success
attempt 1 1 success
expect_passed "a run in which every job passed" 1

start
run 5 "$other" failure
attempt 5 1 failure
run 4 "$same" none
attempt 4 1 success none
run 3 "$same" success
attempt 3 1 success
run 2 "$same" cancelled
attempt 2 1 success cancelled
run 1 "$same_too" success
attempt 1 1 success success success skipped
expect_passed "a run that passed, with a draft, a stopped run, one still going and one that failed on other files" 3

start
run 1 "$other" success
attempt 1 1 success
expect_not "a run on other files, as main moved on" "no run of #7 passed"

# What main got since CI checked the pull request.
# usage: differs <command that changes the files>
differs() {
  start
  run 1 "$(commit "$1")" success
  attempt 1 1 success
}
scripts='echo new | tee .github/scripts/{check-load,compare-load}.sh .github/workflows/load.yml'
differs "$scripts"
expect_passed "a run on other scripts that no job on macOS uses" 1
grep -qF " differ: .github/scripts/check-load.sh, .github/scripts/compare-load.sh, .github/workflows/load.yml." output || fail "it does not say which files differ"
differs 'echo new | tee README.md site/index.html'
expect_passed "a run on other documents" 1
for file in src/main.ts checks/Tests/Hotkey.swift package.json .github/scripts/check-app.sh .github/workflows/{ci,_verify}.yml new-file .github/scripts/new.sh; do
  differs "$scripts $file"
  expect_not "a run on another $file, along with scripts that no job on macOS uses" "no run of #7 passed"
done
differs 'rm src/old.ts'
expect_not "a run without a file that is merged" "no run of #7 passed"
differs 'mv src/old.ts README.md'
expect_not "a run on a file that is merged as a document" "no run of #7 passed"
differs 'chmod +x src/main.ts'
expect_not "a run on a file that is merged as not executable" "no run of #7 passed"

# When the build of the Swift checks fails, the jobs that need it are skipped,
# until it is run again.
start
run 1 "$same" success
attempt 1 1 success success success success success failure success success success skipped skipped skipped skipped skipped success
attempt 1 2 success
expect_passed "a run that passed when its failed jobs were run again" 1

start
run 1 "$same" success
attempt 1 1 success success success success success success success cancelled success
attempt 1 2 success
expect_passed "a run that passed when a job that ran out of its time was run again" 1

start
run 3 "$same" failure
attempt 3 1 success success success success success success success success failure success
run 2 "$same" success
attempt 2 1 success
run 1 "$same_too" cancelled
attempt 1 1 success success success success success success success success failure cancelled
expect_passed "a run that passed, with others that failed on the same files" 2

start
run 1 "$same" failure
attempt 1 1 success
attempt 1 2 success success success success success success success success failure success
expect_not "a run that failed when it was run again" "no run of #7 passed"

start
run 1 "$same" success
attempt 1 1 success success success skipped
expect_not "a run of a draft, which skipped the jobs on macOS" "no run of #7 passed"

start
run 1 "$same" none
attempt 1 1 success none
expect_not "a run still going" "no run of #7 passed"

# As for a pull request of release-please.
start
expect_not "a pull request without a run" "no run of #7 passed"
run 1 "$same" success
jq -n '{jobs: []}' >jobs-1.json
expect_not "a run without a job" "no run of #7 passed"

start
run 1 "$same" success 6
attempt 1 1 success
expect_not "a run of another pull request from the same branch" "no run of #7 passed"

# The one that passed is the oldest of more than GitHub gives at once.
start
for ((id = 120; id > 1; id--)); do run "$id" "$other" success; done
run 1 "$same" success
attempt 1 1 success
expect_passed "a run that passed behind 119 others" 1

# With more jobs than GitHub gives at once, the skipped one after the others.
start
run 1 "$same" success
jq -n '{jobs: [range(140) | {name: "\(.)", run_attempt: 1, conclusion: (if . == 139 then "skipped" else "success" end)}]}' >jobs-1.json
expect_not "a skipped job behind 139 others" "no run of #7 passed"

start
jq '.[0].merge_commit_sha = "another"' pulls.json >changed && mv changed pulls.json
run 1 "$same" success
attempt 1 1 success
expect_not "a commit that only belongs to a pull request" "no pull request was merged as $merged"
echo '[]' >pulls.json
expect_not "a commit without a pull request" "no pull request was merged as $merged"

# GitHub gives no answer to one of the requests.
for missing in pulls.json runs.json jobs-1.json; do
  start
  run 1 "$same" success
  attempt 1 1 success
  rm "$missing"
  expect_not "a pull request GitHub gives no $missing for" "a request to GitHub failed"
done
start
run 1 "${same//[0-9a-f]/1}" success
attempt 1 1 success
expect_not "a run on a commit GitHub does not give" "a request to GitHub failed"

echo "ok: only what passed in a pull request, on the same files that macOS uses, counts as passed"

#!/usr/bin/env bash
# Checks for which commits of main passed-in-pull-request.sh says that CI
# passed in the pull request, on a repository made here and with a gh that answers
# from the files below. A commit it says so of by mistake reaches main without the
# app being checked.
#
# usage: check-passed-in-pull-request.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
script="$scripts/passed-in-pull-request.sh"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako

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

# What GitHub has: the commits CI checked, each under a tag. The clone below has
# main alone, as the job on a push to main does.
# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
git init --quiet --initial-branch=main github
git -C github config user.name check
git -C github config user.email check@example.com

# usage: checked <tag> <command that changes what was merged into what was checked>
checked() {
  git -C github checkout --quiet --detach main
  (cd github && bash -c "$2")
  git -C github add --all
  git -C github commit --quiet --allow-empty --message "$1"
  git -C github tag "$1"
}

mkdir -p github/src github/checks github/docs
(cd github && echo old | tee README.md AGENTS.md src/AGENTS.md src/main.ts src/old.ts docs/README.md checks/Checks.swift >/dev/null)
git -C github add --all
git -C github commit --quiet --message merged
checked same true
checked same-too true
checked other 'echo new >src/main.ts'
checked documents 'echo new | tee README.md AGENTS.md checks/AGENTS.md checks/CLAUDE.md && rm src/AGENTS.md' >/dev/null
checked documents-and-code 'echo new | tee README.md checks/Checks.swift' >/dev/null
checked renamed 'git mv src/old.ts checks/AGENTS.md'
checked other-readme 'echo new >docs/README.md'
git -C github checkout --quiet main
git clone --quiet --no-tags --single-branch "file://$PWD/github" clone
merged="$(git -C clone rev-parse HEAD)"

# The jobs of a run of CI on a pull request that is ready for review.
names=(decide "verify / lint" "verify / swift-format" "verify / app / build" "verify / app / build-old" "verify / test"
  "verify / app / sign" "verify / package" "verify / check (1/3)" "verify / check (2/3)" "verify / check (3/3)" "verify / check-update" report)

# usage: attempt <run> <attempt> <conclusion of each job, the last for the rest too>...
attempt() {
  local run="$1" number="$2" name conclusion runner
  shift 2
  for name in "${names[@]}"; do
    conclusion="$1"
    if (($# > 1)); then shift; fi
    case "$name" in
    decide | "verify / lint" | "verify / swift-format" | report) runner=ubuntu-latest ;;
    *) runner=macos-latest ;;
    esac
    jq -n --arg name "$name" --arg conclusion "$conclusion" --argjson attempt "$number" --arg runner "$runner" \
      '{$name, run_attempt: $attempt, labels: [$runner], conclusion: (if $conclusion == "none" then null else $conclusion end)}'
  done >>"jobs-$run"
  jq -s '{jobs: .}' "jobs-$run" >"jobs-$run.json"
}

# usage: run <id> <what it checked> <its conclusion> [<pull request> [<event>]]
run() {
  local checked
  checked="$(git -C github rev-parse --verify --quiet "$2")" || checked="$2"
  jq -n --argjson id "$1" --arg checked "$checked" --arg conclusion "$3" --arg pull "${4:-7}" --arg event "${5:-pull_request}" '{
    $id, $event, head_branch: "claude/feature", html_url: "https://github.com/run/\($id)",
    conclusion: (if $conclusion == "none" then null else $conclusion end),
    referenced_workflows: [{path: "koki-develop/hako/.github/workflows/_verify.yml", sha: $checked, ref: "refs/pull/\($pull)/merge"}]
  }' >>runs
  jq -s '{workflow_runs: .}' runs >runs.json
}

# Every case starts from a pull request that was merged as the last commit of main.
start() {
  rm -f runs ./*.json jobs-*
  jq -n --arg merged "$merged" '[{number: 7, merge_commit_sha: $merged, head: {ref: "claude/feature"}}]' >pulls.json
  jq -n '{workflow_runs: []}' >runs.json
}

decide() { (cd clone && "$script" "$merged") >output 2>&1; }

expect_passed() {
  decide || fail "$1 does not count as passed"
  grep -qF "https://github.com/run/$2." output || fail "$1 does not name run $2, which passed"
}
# usage: expect_not <what> <a part of the reason>
expect_not() {
  if decide; then fail "$1 counts as passed"; fi
  grep -qF "$2" output || fail "$1 is not said to be the reason"
}

start
run 1 same success
attempt 1 1 success
expect_passed "a run in which every job passed" 1

start
run 5 other failure
attempt 5 1 failure
run 4 same none
attempt 4 1 success none
run 3 same success
attempt 3 1 success
run 2 same cancelled
attempt 2 1 success cancelled
run 1 same-too success
attempt 1 1 success success success skipped
expect_passed "a run that passed, with a draft, a stopped run, one still going and one that failed on other files" 3

start
run 1 documents success
attempt 1 1 success
expect_passed "a run on other documents" 1

# lint reads the documents, and main runs it whatever this says.
start
run 3 same success
attempt 3 1 success
run 2 documents failure
attempt 2 1 success failure success
run 1 same success
attempt 1 1 success cancelled success
attempt 1 2 success
expect_passed "a run that passed, with others in which only jobs on Linux failed" 1

start
run 2 same success
attempt 2 1 success
run 1 documents failure
attempt 1 1 success success success success success success success success failure success
expect_not "a run that passed after a check failed with other documents" "a job on macOS failed on the same files"

start
run 2 same success
attempt 2 1 success
run 1 same failure
attempt 1 1 success failure success
jq '.jobs[].labels = []' jobs-1.json >changed && mv changed jobs-1.json
expect_not "a run that passed after a job failed that does not say where it ran" "a job on macOS failed on the same files"

start
run 1 documents success
attempt 1 1 success success success skipped
expect_not "a run of a draft on other documents" "no run of #7 passed"

for files in documents-and-code renamed other-readme; do
  start
  run 1 "$files" success
  attempt 1 1 success
  expect_not "a run on the files of \"$files\"" "no run of #7 passed"
done

start
run 1 other success
attempt 1 1 success
expect_not "a run on other files, as main moved on" "no run of #7 passed"

start
run 1 same success
attempt 1 1 success success success success success success success success failure success
attempt 1 2 success
expect_not "a run that passed when it was run again" "a job on macOS failed on the same files"

start
run 2 same success
attempt 2 1 success
run 1 same-too cancelled
attempt 1 1 success success success success success success success success failure cancelled
expect_not "a run that passed after another was stopped with a failed job" "a job on macOS failed on the same files"

start
run 1 same success
attempt 1 1 success success success success success success success cancelled success
attempt 1 2 success
expect_not "a run that passed when a job that ran out of its time was run again" "a job on macOS failed on the same files"

# With more jobs than GitHub gives at once, the one that failed after those of
# the later attempts.
start
run 1 same success
for ((number = 12; number > 1; number--)); do attempt 1 "$number" success; done
attempt 1 1 failure
expect_not "a failed job behind 132 others" "a job on macOS failed on the same files"

start
run 1 same success
attempt 1 1 success success success skipped
expect_not "a run of a draft, which skipped the jobs on macOS" "no run of #7 passed"

start
run 1 same none
attempt 1 1 success none
expect_not "a run still going" "no run of #7 passed"

# As for a pull request of release-please.
start
expect_not "a pull request without a run" "no run of #7 passed"
run 1 same success
jq -n '{jobs: []}' >jobs-1.json
expect_not "a run without a job" "no run of #7 passed"

start
run 1 same success 6
attempt 1 1 success
expect_not "a run of another pull request from the same branch" "no run of #7 passed"

# The one that failed is the oldest of more than GitHub gives at once.
start
for ((id = 120; id > 1; id--)); do run "$id" other success; done
run 1 same failure
attempt 1 1 failure
run 0 same success
attempt 0 1 success
expect_not "a failed run behind 119 others" "a job on macOS failed on the same files"

start
jq '.[0].merge_commit_sha = "another"' pulls.json >changed && mv changed pulls.json
run 1 same success
attempt 1 1 success
expect_not "a commit that only belongs to a pull request" "no pull request was merged as $merged"
echo '[]' >pulls.json
expect_not "a commit without a pull request" "no pull request was merged as $merged"

# GitHub gives no answer to one of the requests.
for missing in pulls.json runs.json jobs-1.json; do
  start
  run 2 same success
  attempt 2 1 success
  run 1 same-too failure
  attempt 1 1 failure
  rm "$missing"
  expect_not "a pull request GitHub gives no $missing for" "a request to GitHub failed"
done
start
run 2 same success
attempt 2 1 success
run 1 0123456789012345678901234567890123456789 failure
attempt 1 1 failure
expect_not "a pull request with a commit GitHub does not give" "a request to GitHub failed"

# A job on Linux that failed does not count, as main runs those that check
# something whatever passed. One that waits for another could be skipped there, and
# so could one with a condition, on the job or a step of it, and all of them if
# _verify.yml had one.
# shellcheck disable=SC2016 # The ${} in it is JavaScript's.
bun -e '
  const [ci, verify, app] = await Promise.all(
    ["ci", "_verify", "_app"].map(async (name) => Bun.YAML.parse(await Bun.file(`${process.argv[1]}/${name}.yml`).text()).jobs),
  );
  const onLinux = (job) => !String(job["runs-on"] ?? "macos").startsWith("macos");
  const wrong = [
    ...Object.entries(verify).filter(([, job]) => onLinux(job) && (job.needs || [job, ...job.steps].some((part) => part.if))).map(([name]) => `${name} of _verify.yml`),
    ...Object.entries(app).filter(([, job]) => onLinux(job)).map(([name]) => `${name} of _app.yml`),
    ...(ci.verify.if ? ["verify of ci.yml"] : []),
  ];
  if (!Object.values(verify).some(onLinux)) wrong.push("all of _verify.yml");
  if (wrong.length > 0) {
    console.log(wrong.join(", "));
    process.exit(1);
  }
' "$scripts/../workflows" >output 2>&1 || fail "a job on Linux may not run on main, so passed-in-pull-request.sh has to count when it fails"

echo "ok: only what passed in a pull request, on the same files but for documents, counts as passed"

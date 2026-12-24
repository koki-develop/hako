#!/usr/bin/env bash
# Checks which runs of CI on main stop-ci.sh stops, on a repository made here and
# with a gh that answers from the file runs, and when the mark of a Rust cache
# (rust-caches-made-key.sh) counts for what is checked out. A run stopped by
# mistake leaves a commit of main that nothing checked, and a mark that counts by
# mistake leaves the pull requests with an old cache.
#
# usage: check-main-ci.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cd "$workdir"
export PATH="$workdir/bin:$PATH" GITHUB_REPOSITORY=koki-develop/hako

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

mkdir bin repository
cat >bin/gh <<'GH'
#!/usr/bin/env bash
# Answers `gh api` as GitHub does. runs has a line for each run: its id, its
# status, the event and the branch it is of, and its commit. saving has the step
# that a job of every run is in, one line for each time it is asked. What is
# cancelled goes to stopped, unless a cache is being saved.
set -euo pipefail
cd "$(dirname "$0")/.."
while (($# > 0)); do
  case "$1" in
  --jq) filter="$2" && shift ;;
  -X) shift ;;
  -f | -F)
    case "$2" in
    event=*) event="${2#*=}" ;;
    branch=*) branch="${2#*=}" ;;
    esac
    shift
    ;;
  repos/*) path="${1#repos/koki-develop/hako/}" ;;
  esac
  shift
done
case "$path" in
actions/workflows/ci.yml/runs)
  if [[ -e no-list ]]; then echo "gh: HTTP 502" >&2 && exit 1; fi
  jq -Rn --arg event "$event" --arg branch "$branch" '{workflow_runs: [inputs | split(" ")
    | {id: .[0], status: .[1], event: .[2], head_branch: .[3], head_sha: .[4]}
    | select(.event == $event and .head_branch == $branch)]}' <runs | jq -r "$filter"
  ;;
actions/runs/*/jobs*)
  if [[ -e no-jobs ]]; then echo "gh: HTTP 502" >&2 && exit 1; fi
  jq -n --arg step "$(head -n 1 saving)" '{jobs: [{steps: []}, {steps: [
    {name: "Post Run actions/checkout@v7.0.1", status: "completed"}, {name: $step, status: "in_progress"}]}]}' | jq -r "$filter"
  sed -i.bak 1d saving
  ;;
actions/runs/*/cancel)
  run="$(cut -d/ -f3 <<<"$path")"
  if [[ "$(head -n 1 saving)" == Post* ]]; then echo "$run is saving" >>stopped && exit 0; fi
  if [[ -e no-cancel ]]; then echo "gh: HTTP 409" >&2 && exit 1; fi
  echo "$run" >>stopped
  ;;
*) echo "gh: no answer for $path" >&2 && exit 1 ;;
esac
GH
printf '#!/bin/sh\n' >bin/sleep
chmod +x bin/gh bin/sleep
: >saving

# The settings of whoever runs this, such as signing, are left out.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
cd repository
git init --quiet
git config user.name check
git config user.email check@example.com

# usage: commit <file>: a commit that changes it, whose name goes in `made`.
commit() {
  mkdir -p "$(dirname "$1")"
  echo more >>"$1"
  git add --all
  git commit --quiet --message "$1"
  made="$(git rev-parse HEAD)"
}

# usage: stops <older|same> <commit> <runs that stop, or -> <what happens> [<before>]
# <before> is what main was before the push, the commit before when it is left out.
# The first commit of all has a run that is done.
stops() {
  : >../stopped
  echo "0 completed push main $root" >>../runs
  git checkout --quiet "$2"
  "$scripts/stop-ci.sh" "$1" "$2" "${5:-$2^}" >../output 2>&1 || fail "$4: it fails, saying $(cat ../output)"
  local stopped
  stopped="$(paste -sd ' ' ../stopped)"
  [[ "${stopped:--}" == "$3" ]] || fail "$4: it stops ${stopped:-nothing}, and not $3"
}

commit src/main.ts
root="$made"
commit src/main.ts
first="$made"
commit src/main.ts
checked="$made"
commit src/main.ts
newer="$made"
git checkout --quiet "$checked"
commit README.md
documents="$made"
git checkout --quiet "$checked"
commit src-tauri/Cargo.toml
release="$made"
git checkout --quiet "$release"
commit src/main.ts
after_release="$made"

# Each of the commits was pushed while everything ran for the one before.
runs() {
  cat >../runs <<RUNS
1 completed push main $first
2 in_progress push main $checked
3 queued push main $1
4 in_progress pull_request main $checked
5 in_progress schedule main $checked
6 in_progress push other $checked
RUNS
}
runs "$newer"
stops older "$newer" 2 "a commit that passed in its pull request, or that CI checks itself, comes"
stops older "$checked" - "an older commit asks after the newer one has come"
runs "$documents"
stops older "$documents" - "a commit of documents alone comes"
runs "$release"
stops older "$release" 2 "the commit of a release comes"
stops same "$release" 3 "the release of that commit is made"
stops same "$after_release" - "a release is made of a commit that CI does not run for"
cat >../runs <<RUNS
3 pending push main $newer
2 waiting push main $checked
1 in_progress push main $first
RUNS
stops older "$newer" "2 1" "the last of three commits comes"
stops older "$checked" 1 "the one in the middle comes last"
: >../runs
stops older "$newer" - "nothing runs"
runs "$newer"
touch ../no-cancel
stops older "$newer" - "GitHub does not stop the run"
rm ../no-cancel
save="Post Run koki-develop/hako/.github/actions/rust-cache@$checked"
printf '%s\n' "$save" "$save" "Run cargo test" >../saving
stops older "$newer" 2 "the run is saving a cache"
: >../saving
touch ../no-jobs
stops older "$newer" 2 "GitHub does not say what the jobs do"
rm ../no-jobs
touch ../no-list
stops older "$newer" - "GitHub does not say what runs"
rm ../no-list
cat >../runs <<RUNS
2 in_progress push main 0123456789012345678901234567890123456789
RUNS
stops older "$newer" - "the commit of the run is not one before it"

# A commit is in the middle while everything runs for the one before.
# usage: in_between <file the middle one changes> <runs that stop> <what happens>
in_between() {
  git checkout --quiet "$checked"
  commit "$1"
  local middle="$made"
  commit src/main.ts
  cat >../runs <<RUNS
1 in_progress push main $checked
2 in_progress push main $middle
3 queued push main $made
RUNS
  stops older "$made" "$2" "$3"
}
in_between README.md "1 2" "a commit of code comes after one of documents"
in_between src-tauri/Cargo.lock "1 2" "a commit comes after one that changes the crates"

# A push that brings a commit for each pull request of a stack has one run, of
# the last commit.
# usage: stack <file of the first> <file of the second>
stack() {
  git checkout --quiet "$checked"
  commit "$1"
  commit "$2"
}
stack src/main.ts README.md
cat >../runs <<RUNS
1 in_progress push main $checked
2 queued push main $made
RUNS
stops older "$made" 1 "a stack of code and then of documents comes" "$checked"
# usage: after_stack <file of the first> <runs that stop> <what happens>
after_stack() {
  stack "$1" src/main.ts
  local top="$made"
  commit src/main.ts
  cat >../runs <<RUNS
1 completed push main $checked
2 in_progress push main $top
3 queued push main $made
RUNS
  stops older "$made" "$2" "$3"
}
after_stack src/main.ts 2 "a commit comes after a stack"
after_stack src-tauri/Cargo.lock 2 "a commit comes after a stack whose first changes the crates"
cat >../runs <<RUNS
2 in_progress push main $checked
RUNS
git checkout --quiet "$newer"
if "$scripts/stop-ci.sh" newer "$newer" >/dev/null 2>&1; then fail "it takes a word it does not know"; fi

key() { "$scripts/rust-caches-made-key.sh" "$1"; }
git checkout --quiet "$newer"
made_for="$(key test)"
[[ "$made_for" =~ ^rust-cache-made-test-[0-9a-f]{40}$ ]] || fail "the key of the mark is \"$made_for\""
[[ "$(key build-old)" != "$made_for" ]] || fail "the mark of one job counts for another"
# usage: mark <counts|void> <file>: whether the mark counts after a change to it
mark() {
  local seen=counts
  git checkout --quiet "$newer"
  commit "$2"
  if [[ "$(key test)" != "$made_for" ]]; then seen=void; fi
  [[ "$seen" == "$1" ]] || fail "the mark of a Rust cache is $seen, and not $1, after a change to $2"
}
for file in src-tauri/Cargo.toml src-tauri/Cargo.lock mise.toml .github/actions/setup/action.yml; do
  mark void "$file"
done
for file in src-tauri/src/main.rs src/main.ts checks/Checks.swift .github/workflows/ci.yml README.md; do
  mark counts "$file"
done
# A run that changes the crates saved nothing, and the next changes none.
git checkout --quiet "$newer"
commit src-tauri/Cargo.lock
commit src/main.ts
[[ "$(key test)" != "$made_for" ]] || fail "the mark of a Rust cache counts after a run that saved none"
git revert --no-edit HEAD^ >/dev/null
[[ "$(key test)" == "$made_for" ]] || fail "the mark of a Rust cache does not count once the crates are as they were"

# GitHub finds a mark by its key and by its path, as it is written.
actions="$scripts/../actions"
paths="$(sed -n 's/^ *path: //p' "$actions/rust-cache/action.yml" "$actions/rust-caches-made/action.yml" | sort | uniq -c)"
[[ "$paths" =~ ^\ *3\ [^$'\n']+$ ]] || fail "the mark is not saved and looked for at one path: $paths"
# The step that comes first saves last: a mark saved before the cache would say
# too early that it is there.
order="$(sed -n 's/^.*uses: \(.*\)@.*$/\1/p' "$actions/rust-cache/action.yml" | paste -sd ' ')"
[[ "$order" == "actions/cache Swatinem/rust-cache" ]] || fail "the mark is not saved after the Rust cache, by: $order"
# A mark goes by the id of its job. One that no job leaves is never found, and
# main would have the jobs run each time.
looked_for="$(sed -n 's/^.*rust-caches-made-key.sh \([a-z-]*\))".*$/\1/p' "$actions/rust-caches-made/action.yml")"
[[ -n "$looked_for" ]] || fail "no mark is looked for"
for job in $looked_for; do
  grep -qx "  $job:" "$scripts/../workflows/_verify.yml" "$scripts/../workflows/_app.yml" || fail "the mark of $job is looked for, and there is no such job"
done

echo "ok: only what is checked elsewhere is stopped on main, and the mark of a Rust cache counts until what it is made from changes"

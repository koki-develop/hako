#!/usr/bin/env bash
# Succeeds when CI already passed for what is in <commit>, a commit of main, in
# the pull request it was merged from, so that the app does not have to be
# checked again. What it says goes on the page of the run.
#
# CI checks a pull request on a commit that merges it into main as main is then.
# If main has moved on since, what is merged is something CI never saw, so the
# files of the two commits are compared, but for those that no job on macOS uses
# (unused-on-macos.sh). The jobs on Linux run in any case.
#
# One run of the pull request on the same files that passed is enough, also when
# another failed or when its failed jobs were run again: what fails only now and
# then is for daily.yml to find, and main does not run everything once more for
# it. It has to have skipped no job, as a draft skips those on macOS.
#
# Anything else, such as GitHub giving no answer, makes it fail, and everything
# runs.
#
# usage, at the root of the repository with the commits of main in it:
#   passed-in-pull-request.sh <commit>
set -euo pipefail

commit="$1"
repo="repos/$GITHUB_REPOSITORY"
# shellcheck source=.github/scripts/unused-on-macos.sh
source "$(dirname "$0")/unused-on-macos.sh"

run_everything() {
  echo "Everything runs: $1."
  exit 1
}
trap 'echo "Everything runs: a request to GitHub failed, as the log says."' ERR

pull="$(gh api "$repo/commits/$commit/pulls" --jq "[.[] | select(.merge_commit_sha == \"$commit\")][0] // empty | [.number, .head.ref] | @tsv")"
[[ -n "$pull" ]] || run_everything "no pull request was merged as $commit"
IFS=$'\t' read -r number branch <<<"$pull"

# A branch can have been used for more than one pull request. The run says which
# commit it took the workflow it calls from, which is the one it checked. Its
# conclusion is that of its last attempt.
runs="$(gh api --paginate -X GET "$repo/actions/workflows/ci.yml/runs" -f event=pull_request -f branch="$branch" -F per_page=100 \
  --jq ".workflow_runs[] | select(.conclusion == \"success\") | . as \$run | first(.referenced_workflows[]? | select(.ref == \"refs/pull/$number/merge\")) | [.sha, \$run.id, \$run.html_url] | @tsv")"

while IFS=$'\t' read -r checked run url; do
  if [[ -z "$run" ]]; then continue; fi
  # It is on no branch, but GitHub gives it by its SHA. The API would compare the
  # two from where they part, which also has all that the pull request changes.
  git fetch --quiet --no-tags origin "$checked"
  differ="$(git diff --name-only --no-renames "$checked" "$commit" -- . "${used_on_macos[@]}")"
  if [[ -n "$differ" ]]; then continue; fi
  # Those of its last attempt, which has the ones that were not run again too.
  jobs="$(gh api --paginate "$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[].conclusion')"
  if [[ -n "$jobs" ]] && ! grep -qvx success <<<"$jobs"; then
    differ="$(git diff --name-only --no-renames "$checked" "$commit")"
    if [[ -z "$differ" ]]; then
      echo "The app is not checked again: #$number passed on the same files, in $url."
    else
      echo "The app is not checked again: #$number passed, in $url. Only files that no job on macOS uses differ: ${differ//$'\n'/, }."
    fi
    exit 0
  fi
done <<<"$runs"

run_everything "no run of #$number passed on the same files that macOS uses without skipping a job"

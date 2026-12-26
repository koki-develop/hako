#!/usr/bin/env bash
# Succeeds when CI already passed for what is in <commit>, a commit of main, in
# the pull request it was merged from, so that the app does not have to be
# checked again. What it says goes on the page of the run.
#
# CI checks a pull request on a commit that merges it into main as main is then.
# If main has moved on since, what is merged is something CI never saw, so the
# files of the two commits are compared, as git does, by their tree.
#
# One run of the pull request on the same files that passed is enough, also when
# another failed or when its failed jobs were run again: what fails only now and
# then is for daily.yml to find, and main does not run everything once more for
# it. It has to have skipped no job, as a draft skips those on macOS.
#
# Anything else, such as GitHub giving no answer, makes it fail, and everything
# runs.
#
# usage: passed-in-pull-request.sh <commit>
set -euo pipefail

commit="$1"
repo="repos/$GITHUB_REPOSITORY"

run_everything() {
  echo "Everything runs: $1."
  exit 1
}
trap 'echo "Everything runs: a request to GitHub failed, as the log says."' ERR

pull="$(gh api "$repo/commits/$commit/pulls" --jq "[.[] | select(.merge_commit_sha == \"$commit\")][0] // empty | [.number, .head.ref] | @tsv")"
[[ -n "$pull" ]] || run_everything "no pull request was merged as $commit"
IFS=$'\t' read -r number branch <<<"$pull"

tree="$(gh api "$repo/git/commits/$commit" --jq .tree.sha)"
# A branch can have been used for more than one pull request. The run says which
# commit it took the workflow it calls from, which is the one it checked. Its
# conclusion is that of its last attempt.
runs="$(gh api --paginate -X GET "$repo/actions/workflows/ci.yml/runs" -f event=pull_request -f branch="$branch" -F per_page=100 \
  --jq ".workflow_runs[] | select(.conclusion == \"success\") | . as \$run | first(.referenced_workflows[]? | select(.ref == \"refs/pull/$number/merge\")) | [.sha, \$run.id, \$run.html_url] | @tsv")"

while IFS=$'\t' read -r checked run url; do
  if [[ -z "$run" ]]; then continue; fi
  # Apart from the test below, which would take an error for other files.
  checked_tree="$(gh api "$repo/git/commits/$checked" --jq .tree.sha)"
  if [[ "$checked_tree" != "$tree" ]]; then continue; fi
  # Those of its last attempt, which has the ones that were not run again too.
  jobs="$(gh api --paginate "$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[].conclusion')"
  if [[ -n "$jobs" ]] && ! grep -qvx success <<<"$jobs"; then
    echo "The app is not checked again: #$number passed on the same files, in $url."
    exit 0
  fi
done <<<"$runs"

run_everything "no run of #$number passed on the same files without skipping a job"

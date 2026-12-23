#!/usr/bin/env bash
# Stops runs of CI on main whose commit is checked elsewhere, so that the Macs
# they hold go to what waits for one. Only runs of ci.yml that a push to main
# started are stopped, never a release, nor the run of a pull request or of the
# morning.
#
# older: the runs of the commits before <commit>. What those brought is in
# <commit> as well, which passed in its pull request or is checked by its own
# run: the last commit of main is always checked. One that changes only
# documents checks nothing, and so stops nothing.
#
# This is not left to `concurrency`, as GitHub does not promise the order of the
# runs in a group: with two merges in a row, the older could stop the newer.
#
# same: the run of <commit> itself, for release.yml to call once it has a
# release to make, as it then runs the same checks on the same commit.
#
# A run that cannot be stopped goes on, which only costs its Macs.
#
# usage, at the root of the repository with <commit> checked out:
# stop-ci.sh <older|same> <commit>
set -euo pipefail

which="$1"
commit="$2"
repo="repos/$GITHUB_REPOSITORY"

if [[ "$which" == older ]] && "$(dirname "$0")/only-docs.sh"; then
  echo "Nothing is stopped: $commit changes only documents."
  exit 0
fi

runs="$(gh api -X GET "$repo/actions/workflows/ci.yml/runs" -f event=push -f branch=main -F per_page=50 \
  --jq '.workflow_runs[] | select(.status != "completed") | [.id, .head_sha] | @tsv')"

while IFS=$'\t' read -r run sha; do
  if [[ -z "$run" ]]; then continue; fi
  case "$which" in
  older)
    if [[ "$sha" == "$commit" ]]; then continue; fi
    # The runs are not in the order of the commits when two were pushed at once.
    order="$(gh api "$repo/compare/$sha...$commit" --jq .status)" || continue
    if [[ "$order" != ahead ]]; then continue; fi
    ;;
  same) if [[ "$sha" != "$commit" ]]; then continue; fi ;;
  *) echo "FAILED: $which is neither older nor same" >&2 && exit 1 ;;
  esac
  if gh api -X POST "$repo/actions/runs/$run/cancel" --silent; then
    echo "Stopped the run $run of $sha."
  else
    echo "The run $run of $sha could not be stopped."
  fi
done <<<"$runs"

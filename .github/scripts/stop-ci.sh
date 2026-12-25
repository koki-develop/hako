#!/usr/bin/env bash
# Stops runs of CI on main whose commit is checked elsewhere, so that the Macs
# they hold go to what waits for one. Only runs of ci.yml that a push to main
# started are stopped, never a release, nor the run of a pull request or of the
# morning.
#
# older: the runs of the commits before <commit>. What those brought is in
# <commit> as well, which passed in its pull request or is checked by its own
# run: the last commit of main is always checked. One that changes only
# documents checks nothing, and so stops nothing. The caches of a run that is
# stopped are made by the last one too (rust-caches-made-key.sh).
#
# This is not left to `concurrency`: GitHub does not promise the order of the
# runs in a group, so with two merges in a row the older could stop the newer.
#
# same: the run of <commit> itself, for release.yml to call once it has a
# release to make, as it then runs the same checks on the same commit, or knows
# that what is in it passed already (passed-before-release.sh).
#
# A run that is saving a cache is stopped only once it has. Stopped halfway, it
# leaves the key of the cache taken with nothing under it, and the runs after it
# cannot save theirs.
#
# A run that cannot be stopped goes on, which only costs its Macs.
#
# usage, at the root of the repository with <commit> checked out, and for older
# with all that came before it:
#   stop-ci.sh older <commit> <what main was before the push of it>
#   stop-ci.sh same <commit>
set -euo pipefail

which="$1"
commit="$2"
scripts="$(dirname "$0")"
repo="repos/$GITHUB_REPOSITORY"

# usage: is_done_with <commit of a run>
is_done_with() {
  case "$which" in
  older)
    # The runs are not in the order of the commits when two were pushed at once.
    [[ "$1" != "$commit" ]] && git merge-base --is-ancestor "$1" "$commit" 2>/dev/null
    ;;
  same) [[ "$1" == "$commit" ]] ;;
  *) echo "FAILED: $which is neither older nor same" >&2 && exit 1 ;;
  esac
}

# usage: is_saving <run>
# An action saves its cache in a step that GitHub adds at the end of the job.
is_saving() {
  local saving
  saving="$(gh api "$repo/actions/runs/$1/jobs?per_page=100" \
    --jq 'any(.jobs[].steps[]?; .status == "in_progress" and (.name | startswith("Post ")))')" || return 1
  [[ "$saving" == true ]]
}

if [[ "$which" == older ]] && "$scripts/only-docs.sh" "$3"; then
  echo "Nothing is stopped: $commit changes only documents."
  exit 0
fi

if ! runs="$(gh api -X GET "$repo/actions/workflows/ci.yml/runs" -f event=push -f branch=main -F per_page=50 \
  --jq '.workflow_runs[] | [.id, .status, .head_sha] | @tsv')"; then
  echo "Nothing is stopped: GitHub does not say what runs."
  exit 0
fi

while IFS=$'\t' read -r run status sha; do
  if [[ -z "$run" || "$status" == completed ]] || ! is_done_with "$sha"; then continue; fi
  while is_saving "$run"; do sleep 5; done
  if gh api -X POST "$repo/actions/runs/$run/cancel" --silent; then
    echo "Stopped the run $run of $sha."
  else
    echo "The run $run of $sha could not be stopped."
  fi
done <<<"$runs"

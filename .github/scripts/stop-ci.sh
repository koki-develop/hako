#!/usr/bin/env bash
# Stops runs of CI on main whose commit is checked elsewhere, so that the Macs
# they hold go to what waits for one. Only runs of ci.yml that a push to main
# started are stopped, never a release, nor the run of a pull request or of the
# morning.
#
# older: the runs of the commits before <commit>. What those brought is in
# <commit> as well, which passed in its pull request or is checked by its own
# run: the last commit of main is always checked. One that changes only
# documents checks nothing, and so stops nothing. The run of a commit that has
# the caches made anew goes on, as those after it do not make them.
#
# This is not left to `concurrency`: GitHub does not promise the order of the
# runs in a group, so with two merges in a row the older could stop the newer,
# and it would stop the runs that make caches too.
#
# same: the run of <commit> itself, for release.yml to call once it has a
# release to make, as it then runs the same checks on the same commit.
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

# usage: made_caches <commit of a run>
# A push has a run for its last commit alone, so what the push brought starts
# after the commit before it that has a run. Without one, the caches count as
# changed.
made_caches() {
  local before
  before="$(grep -m1 -xFf <(cut -f3 <<<"$runs") < <(git rev-list --max-count=50 "$1^"))" || true
  "$scripts/caches-changed.sh" "$before" "$1" 2>/dev/null
}

# usage: is_done_with <commit of a run>
is_done_with() {
  case "$which" in
  older)
    # The runs are not in the order of the commits when two were pushed at once.
    [[ "$1" != "$commit" ]] && git merge-base --is-ancestor "$1" "$commit" 2>/dev/null && ! made_caches "$1"
    ;;
  same) [[ "$1" == "$commit" ]] ;;
  *) echo "FAILED: $which is neither older nor same" >&2 && exit 1 ;;
  esac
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
  if gh api -X POST "$repo/actions/runs/$run/cancel" --silent; then
    echo "Stopped the run $run of $sha."
  else
    echo "The run $run of $sha could not be stopped."
  fi
done <<<"$runs"

#!/usr/bin/env bash
# Deletes the branches whose name starts with <prefix>, that no open pull
# request uses, and that nobody has pushed to for <days> days. GitHub itself
# deletes the branch of a pull request when it is merged, which leaves those
# that are never merged, such as a branch pushed only to try something.
#
# The days count from the last push and not from the last commit, as a branch
# just made from an old commit is not stale.
#
# It says what it does with each branch, and the commit the branch is at. To
# bring a branch back:
#   gh api repos/<repository>/git/refs -f ref=refs/heads/<branch> -f sha=<commit>
#
# usage: delete-stale-branches.sh <prefix> <days> [--dry-run]
set -euo pipefail

prefix="$1"
days="$2"
dry_run="${3:-}"
repo="repos/$GITHUB_REPOSITORY"

# ISO 8601 in UTC, as GitHub gives the time of a push, so that the two compare
# as text.
limit="$(date -u -d "$days days ago" +%Y-%m-%dT%H:%M:%SZ)"
# Deleting the branch a pull request goes into closes that pull request.
in_use="$(gh api --paginate "$repo/pulls?state=open&per_page=100" --jq '.[] | .head.ref, .base.ref')"
branches="$(gh api --paginate "$repo/branches?per_page=100" --jq '.[] | [.name, .commit.sha] | @tsv')"

while IFS=$'\t' read -r branch sha; do
  if [[ "$branch" != "$prefix"* ]]; then continue; fi
  if grep -Fqx -- "$branch" <<<"$in_use"; then
    echo "kept: $branch $sha, which an open pull request uses"
    continue
  fi
  pushed="$(gh api "$repo/activity?ref=refs/heads/$branch&per_page=1" --jq '.[].timestamp')"
  if [[ -z "$pushed" ]]; then
    echo "FAILED: GitHub gives no push to $branch, so how old it is is not known" >&2
    exit 1
  fi
  if [[ "$pushed" > "$limit" ]]; then
    what="kept"
  elif [[ "$dry_run" == "--dry-run" ]]; then
    what="to delete"
  else
    gh api -X DELETE "$repo/git/refs/heads/$branch"
    what="deleted"
  fi
  echo "$what: $branch $sha, last pushed to at $pushed"
done <<<"$branches"

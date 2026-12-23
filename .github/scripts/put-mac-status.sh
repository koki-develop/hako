#!/usr/bin/env bash
# Puts the status "mac" on the commit of a pull request that CI checked: success
# or failure. A success goes on those below it in its stack as well, as they are
# merged together and the checked one holds what they change. One that has a
# commit the checked one lacks is left out, as nothing checked that. A failure
# says nothing of those below.
#
# usage: put-mac-status.sh <pull request> <commit> success|failure
set -euo pipefail

number="$1"
head="$2"
state="$3"
repo="repos/$GITHUB_REPOSITORY"

commits="$head"
if [[ "$state" == success ]]; then
  stack="$(gh api "$repo/pulls/$number" --jq '.stack.number // empty')"
  if [[ -n "$stack" ]]; then
    commits="$(gh api "$repo/stacks/$stack" --jq '.pull_requests[] | select(.state == "open") | .head.sha')"
  fi
fi

for commit in $commits; do
  behind="$(gh api "$repo/compare/$commit...$head" --jq .behind_by)"
  if [[ "$behind" != 0 ]]; then
    echo "$commit has $behind commits that were not checked: no status"
    continue
  fi
  gh api "$repo/statuses/$commit" -f state="$state" -f context=mac \
    -f target_url="$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID" --jq "\"\(.context) of $commit: \(.state)\""
done

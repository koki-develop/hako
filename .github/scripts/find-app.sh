#!/usr/bin/env bash
# Looks for a signed app that a run of CI already made from what is checked out,
# so that check-named.yml and load.yml do not build it again. _app.yml keeps each app it
# signs under the fingerprint of what it was made from (app-fingerprint.sh).
#
# It writes to $GITHUB_OUTPUT the name the app is kept under and, when there is
# one, the run that made it, the newest if there are several, and the commit that
# app says it is from. An app from a fork does not count: whoever opened its pull
# request decided what is in it.
#
# usage: GH_TOKEN=<token> find-app.sh
set -euo pipefail

name="hako-app-$("$(dirname "$0")/app-fingerprint.sh")"
echo "name=$name" >>"$GITHUB_OUTPUT"
found="$(gh api "repos/{owner}/{repo}/actions/artifacts?name=$name&per_page=100" --jq '
  [.artifacts[] | select((.expired | not) and .workflow_run.head_repository_id == .workflow_run.repository_id)]
  | max_by(.created_at)
  | select(.)
  | "\(.workflow_run.id) \(.workflow_run.head_sha)"')"
if [[ -z "$found" ]]; then
  echo "There is no app made from this ($name): it is built and signed"
  exit
fi
read -r run commit <<<"$found"
echo "The app of the run $run is made from this, at $commit ($name)"
printf 'run=%s\ncommit=%s\n' "$run" "$commit" >>"$GITHUB_OUTPUT"

#!/usr/bin/env bash
# Succeeds when what is in <commit>, the commit of a release, passed before it
# was released, so that the checks that drive the app, but for some of the
# update, do not have to run again. What it says goes on the page of the run.
# It is so when all of this holds:
#
# - The release changes the version and the changelog alone, as release-please
#   does. Someone can have added a commit to its pull request.
# - The last run of daily.yml passed, whatever commit it was on. What it looks for
#   shows only now and then, and a later commit does not make that go away.
# - The commit before the release passed in its pull request
#   (passed-in-pull-request.sh). When it changes only documents that no job on
#   macOS reads (documents.sh), it is the last one before it that changes more.
#
# Anything else, such as GitHub giving no answer, makes it fail, and everything
# runs.
#
# usage, at the root of the repository with all of main checked out:
#   passed-before-release.sh <commit>
# With -E, the trap below is for the functions too.
set -Eeuo pipefail

commit="$1"
scripts="$(dirname "$0")"
repo="repos/$GITHUB_REPOSITORY"
# shellcheck source=.github/scripts/documents.sh
source "$scripts/documents.sh"

run_everything() {
  echo "Everything runs: $1."
  exit 1
}
trap 'echo "Everything runs: a command failed, as the log says."' ERR

before="$(git rev-parse --verify --quiet "$commit^")" || run_everything "the commit before $commit is not checked out"

# A file that is deleted or new has another letter than M.
changes="$(git diff --name-status --no-renames "$before" "$commit")"
others="$(sed -E '/^M\t(\.release-please-manifest\.json|CHANGELOG\.md|package\.json)$/d; s/^.\t//' <<<"$changes")"
[[ -z "$others" ]] || run_everything "the release changes more than the version: ${others//$'\n'/, }"

# usage: same_but <the version, as a path of jq> <file>
same_but() {
  local old new
  old="$(git show "$before:$2" | jq "del($1)")"
  new="$(git show "$commit:$2" | jq "del($1)")"
  [[ "$old" == "$new" ]] || run_everything "$2 changes in more than its version"
}
same_but .version package.json
same_but '.["."]' .release-please-manifest.json

# From the newest on, up to the first that is over. Those of its earlier attempts
# count too, and so does what failed in one that is still going.
runs="$(gh api -X GET "$repo/actions/workflows/daily.yml/runs" -f branch=main -F per_page=10 \
  --jq '.workflow_runs[] | [.id, .conclusion // "none", .html_url] | @tsv')"
morning=""
while IFS=$'\t' read -r run conclusion url; do
  if [[ -z "$run" ]]; then continue; fi
  jobs="$(gh api --paginate "$repo/actions/runs/$run/jobs?filter=all&per_page=100" --jq '.jobs[] | .conclusion // "none"')"
  if [[ "$conclusion" != @(success|none) ]] || grep -qxE "failure|cancelled" <<<"$jobs"; then
    run_everything "the checks of the morning failed on main, in $url"
  fi
  if [[ "$conclusion" == success ]]; then morning=passed && break; fi
done <<<"$runs"
[[ -n "$morning" ]] || run_everything "the checks of the morning have not passed on main"

code="$before"
while git diff --quiet "$code^" "$code" -- . "${without_documents[@]}"; do code="$(git rev-parse "$code^")"; done
exec "$scripts/passed-in-pull-request.sh" "$code"

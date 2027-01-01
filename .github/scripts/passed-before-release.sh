#!/usr/bin/env bash
# Succeeds when what is in <commit>, the commit of a release, passed before it
# was released, so that the checks that drive the app, but for some of the
# update, do not have to run again. What it says goes on the page of the run.
# It is so when all of this holds:
#
# - The release changes the version and the changelog alone, as release-please
#   does. Someone can have added a commit to its pull request.
# - The commit before the release passed in its pull request
#   (passed-in-pull-request.sh). When it did not, but changes only what no job on
#   macOS uses (unused-on-macos.sh), the one before it counts instead, and so on.
#
# A failed run of daily.yml does not hold up a release: what it finds shows only
# now and then, and running everything once more is no answer to it.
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
# shellcheck source=.github/scripts/unused-on-macos.sh
source "$scripts/unused-on-macos.sh"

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

code="$before"
until said="$("$scripts/passed-in-pull-request.sh" "$code")"; do
  if ! git diff --quiet "$code^" "$code" -- . "${used_on_macos[@]}"; then
    echo "$said"
    exit 1
  fi
  code="$(git rev-parse "$code^")"
done
changed="$(git diff --name-only --no-renames "$code" "$before")"
echo "$said${changed:+ Only files that no job on macOS uses changed after it: ${changed//$'\n'/, }.}"

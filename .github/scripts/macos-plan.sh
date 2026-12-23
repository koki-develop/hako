#!/usr/bin/env bash
# Says whether CI runs the jobs on macOS, and whether the pull request gets the
# status "mac" when all that ran has passed: "put", "none", or "behind", when CI
# has to fail as it cannot tell. Both are said here, together, as the result of
# the jobs does not tell: it is a success as well when those on macOS were
# skipped.
#
# The status says that what would be merged into main was checked on macOS, or
# has nothing to check there. A draft was not checked. Of a stack, the pull
# request on top holds what those below change, so it alone is checked, and they
# get the status from it. One without a stack is on top.
#
# CI checks a pull request as merged into the branch it goes into. When that is
# not main, what it checks is what main will be only if the pull request holds
# main and that branch as they are now. The documents alone say nothing then, as
# they are compared with the branch below.
#
# usage: EVENT=… DRAFT=… TOP=… BASE=… CONTAINS=… ONLY_DOCS=… macos-plan.sh
set -euo pipefail

say() {
  echo "macos=$1"
  echo "status=$2"
  exit 0
}

case "$EVENT" in
push) if [[ "$ONLY_DOCS" == true ]]; then say false none; else say true none; fi ;;
pull_request) : "${DRAFT:?}" "${TOP:?}" "${BASE:?}" ;;
*) echo "macos-plan.sh knows nothing of the event \"$EVENT\"." >&2 && exit 1 ;;
esac

if [[ "$DRAFT" != false || "$TOP" != true ]]; then say false none; fi
if [[ "$BASE" == main ]]; then
  if [[ "$ONLY_DOCS" == true ]]; then say false put; else say true put; fi
fi
: "${CONTAINS:?}"
if [[ "$CONTAINS" == true ]]; then say true put; else say false behind; fi

#!/usr/bin/env bash
# Says whether CI runs the jobs on macOS, and whether the pull request gets the
# status "mac" when all that ran has passed. Both are said here, together, as
# the result of the jobs does not tell: it is a success as well when those on
# macOS were skipped.
#
# The status says that what would be merged into main was checked on macOS, or
# has nothing to check there. A draft was not checked. CI checks a pull request
# as merged into the branch it goes into, so one that goes into another branch
# was not checked with main.
#
# usage: EVENT=… DRAFT=… BASE=… ONLY_DOCS=… macos-plan.sh
set -euo pipefail

macos=true
status=false
case "$EVENT" in
pull_request)
  : "${DRAFT:?}" "${BASE:?}"
  if [[ "$DRAFT" == true || "$ONLY_DOCS" == true ]]; then macos=false; fi
  if [[ "$DRAFT" == false && "$BASE" == main ]]; then status=true; fi
  ;;
push)
  if [[ "$ONLY_DOCS" == true ]]; then macos=false; fi
  ;;
*)
  echo "macos-plan.sh knows nothing of the event \"$EVENT\"." >&2
  exit 1
  ;;
esac

echo "macos=$macos"
echo "status=$status"

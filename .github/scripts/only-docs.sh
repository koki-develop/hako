#!/usr/bin/env bash
# Succeeds when the commit checked out changes only the documents of
# documents.sh, which no job on macOS reads. It is compared with <before>: for
# the merge commit of a pull request its first parent, which is the branch it
# goes into, and for a push what main was before it, as a stack brings a commit
# for each of its pull requests. Any other file, or a diff that fails, makes it
# fail, and macOS runs.
#
# usage, at the root of the repository: only-docs.sh <before>
set -euo pipefail

# shellcheck source=.github/scripts/documents.sh
source "$(dirname "$0")/documents.sh"
git diff --quiet "$1" HEAD -- . "${without_documents[@]}"

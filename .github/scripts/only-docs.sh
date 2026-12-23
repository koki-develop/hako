#!/usr/bin/env bash
# Succeeds when the commit checked out changes only the documents of
# documents.sh, which no job on macOS reads. It is compared with its first
# parent, which for the merge commit of a pull request is the branch it goes
# into. Any other file, or a diff that fails, makes it fail, and macOS runs.
#
# usage, at the root of the repository: only-docs.sh
set -euo pipefail

# shellcheck source=.github/scripts/documents.sh
source "$(dirname "$0")/documents.sh"
git diff --quiet HEAD^ HEAD -- . "${without_documents[@]}"

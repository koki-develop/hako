#!/usr/bin/env bash
# Succeeds when the commit checked out changes only documents that no job on
# macOS reads, neither in the app nor in its checks: the AGENTS.md and CLAUDE.md
# of any folder, and the README.md of the root. It is compared with its first
# parent, which for the merge commit of a pull request is the branch it goes
# into. Any other file, or a diff that fails, makes it fail, and macOS runs.
#
# usage: only-docs.sh
set -euo pipefail

# Without renames, a file renamed to a document counts as deleted too.
git diff --quiet --no-renames HEAD^ HEAD -- . \
  ':(exclude,glob)**/AGENTS.md' ':(exclude,glob)**/CLAUDE.md' ':(exclude)README.md'

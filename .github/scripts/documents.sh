# shellcheck shell=bash
# The documents that nothing on macOS reads, neither the app nor its checks, as
# git pathspecs that leave them out: the AGENTS.md and CLAUDE.md of any folder,
# and the README.md of the root. It is sourced, not run: only-docs.sh and
# app-fingerprint.sh go by it.

# shellcheck disable=SC2034 # Used by those that source it.
without_documents=(':(exclude,glob)**/AGENTS.md' ':(exclude,glob)**/CLAUDE.md' ':(exclude)README.md')

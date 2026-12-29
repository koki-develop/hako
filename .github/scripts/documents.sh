# shellcheck shell=bash
# The documents that nothing on macOS reads, neither the app nor its checks, as
# git pathspecs that leave them out: the AGENTS.md and CLAUDE.md of any folder,
# ARCHITECTURE.md, src/DESIGN.md and src/DESIGN-REASONS.md, the README.md of the root and the
# template of pull requests. The web page in site/ counts as one of them, as no
# part of the app is in it. It is sourced, not run: only-docs.sh and
# app-fingerprint.sh go by it. A new kind of document goes in here only if
# nothing in the app or its checks reads it.

# shellcheck disable=SC2034 # Used by those that source it.
without_documents=(':(exclude,glob)**/AGENTS.md' ':(exclude,glob)**/CLAUDE.md' ':(exclude)ARCHITECTURE.md' ':(exclude)src/DESIGN.md' ':(exclude)src/DESIGN-REASONS.md' ':(exclude)README.md' ':(exclude).github/pull_request_template.md' ':(exclude)site')

# shellcheck shell=bash
# What no job on macOS of _verify.yml uses, neither to make the app nor to check
# it, as git pathspecs that leave it out: the documents of documents.sh, and the
# scripts and workflows here that run on Linux alone or in other workflows. Two
# commits that differ in nothing else give the same results there. It is sourced,
# not run.
#
# A file that is missing here only has the app checked once more, while one too
# many has an app go out that nothing checked, so check-unused-on-macos.sh fails
# when a job on macOS uses one. ci.yml is not here, as it says which of the checks
# run.

# shellcheck source=.github/scripts/documents.sh
source "$(dirname "${BASH_SOURCE[0]}")/documents.sh"

# shellcheck disable=SC2034 # Used by those that source it.
used_on_macos=("${without_documents[@]}"
  ':(exclude).github/scripts/check-agents.sh'
  ':(exclude).github/scripts/check-bundle-again.sh'
  ':(exclude).github/scripts/check-casks-table.sh'
  ':(exclude).github/scripts/check-delete-stale-branches.sh'
  ':(exclude).github/scripts/check-emoji.sh'
  ':(exclude).github/scripts/check-find-app.sh'
  ':(exclude).github/scripts/check-load.sh'
  ':(exclude).github/scripts/check-macos-plan.sh'
  ':(exclude).github/scripts/check-main-ci.sh'
  ':(exclude).github/scripts/check-named-checks.sh'
  ':(exclude).github/scripts/check-named-inputs.sh'
  ':(exclude).github/scripts/check-named.sh'
  ':(exclude).github/scripts/check-only-docs.sh'
  ':(exclude).github/scripts/check-passed-before-release.sh'
  ':(exclude).github/scripts/check-passed-in-pull-request.sh'
  ':(exclude).github/scripts/check-put-mac-status.sh'
  ':(exclude).github/scripts/check-shards.sh'
  ':(exclude).github/scripts/check-unique-names.sh'
  ':(exclude).github/scripts/check-unused-on-macos.sh'
  ':(exclude).github/scripts/check-update-names.sh'
  ':(exclude).github/scripts/check-update-settings.sh'
  ':(exclude).github/scripts/compare-load.sh'
  ':(exclude).github/scripts/delete-stale-branches.sh'
  ':(exclude).github/scripts/find-app.sh'
  ':(exclude).github/scripts/macos-plan.sh'
  ':(exclude).github/scripts/measure-load.sh'
  ':(exclude).github/scripts/only-docs.sh'
  ':(exclude).github/scripts/passed-before-release.sh'
  ':(exclude).github/scripts/passed-in-pull-request.sh'
  ':(exclude).github/scripts/put-mac-status.sh'
  ':(exclude).github/scripts/record-times.sh'
  ':(exclude).github/scripts/stop-ci.sh'
  ':(exclude).github/scripts/swift-stand-ins.sh'
  ':(exclude).github/scripts/unique-names.sh'
  ':(exclude).github/scripts/used-files.sh'
  ':(exclude).github/workflows/check-named.yml'
  ':(exclude).github/workflows/check-rust.yml'
  ':(exclude).github/workflows/daily.yml'
  ':(exclude).github/workflows/delete-stale-branches.yml'
  ':(exclude).github/workflows/load.yml'
  ':(exclude).github/workflows/pages.yml'
  ':(exclude).github/workflows/release.yml'
  ':(exclude).github/workflows/stop-older-ci.yml')

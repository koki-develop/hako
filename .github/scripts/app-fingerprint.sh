#!/usr/bin/env bash
# Prints a fingerprint of what the app is made from: two commits with the same
# one make the same Hako, but for the commit it says it is from. A signed app is
# kept under it, for find-app.sh.
#
# Every file counts, except those below, which have no part in making the app. A
# file that is missing there only has the app built once more, while one too many
# has the checks use an app without the change, so check-find-app.sh checks that
# nothing _app.yml uses is there.
#
# usage: app-fingerprint.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=.github/scripts/documents.sh
source "$scripts/documents.sh"
cd "$scripts/../.."

files="$(git ls-files --stage -- . "${without_documents[@]}" \
  ':(exclude)checks' \
  ':(exclude,glob).github/scripts/check-*.sh' \
  ':(exclude,glob).github/scripts/swift-*.sh' \
  ':(exclude).github/scripts/cask.sh' \
  ':(exclude).github/scripts/delete-stale-branches.sh' \
  ':(exclude).github/scripts/find-app.sh' \
  ':(exclude).github/scripts/compare-load.sh' \
  ':(exclude).github/scripts/macos-plan.sh' \
  ':(exclude).github/scripts/measure-load.sh' \
  ':(exclude).github/scripts/only-docs.sh' \
  ':(exclude).github/scripts/passed-before-release.sh' \
  ':(exclude).github/scripts/passed-in-pull-request.sh' \
  ':(exclude).github/scripts/put-mac-status.sh' \
  ':(exclude).github/scripts/record-times.sh' \
  ':(exclude).github/scripts/sign-update.sh' \
  ':(exclude).github/scripts/stop-ci.sh' \
  ':(exclude).github/scripts/unique-names.sh' \
  ':(exclude).github/scripts/verify-update.sh' \
  ':(exclude).github/workflows/_verify.yml' \
  ':(exclude).github/workflows/check-named.yml' \
  ':(exclude).github/workflows/check-rust.yml' \
  ':(exclude).github/workflows/ci.yml' \
  ':(exclude).github/workflows/daily.yml' \
  ':(exclude).github/workflows/delete-stale-branches.yml' \
  ':(exclude).github/workflows/load.yml' \
  ':(exclude).github/workflows/pages.yml' \
  ':(exclude).github/workflows/release.yml' \
  ':(exclude).github/workflows/stop-older-ci.yml')"
git hash-object --stdin <<<"$files"

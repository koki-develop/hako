#!/usr/bin/env bash
# Prints a fingerprint of what the app is made from: two commits with the same
# one make the same Hako, but for the commit it says it is from. A signed app is
# kept under it, for find-app.sh.
#
# Every file counts, except those below and those of unused-on-macos.sh, which
# have no part in making the app. A file that is missing there only has the app
# built once more, while one too many has the checks use an app without the
# change, so check-find-app.sh checks that nothing _app.yml uses is there.
#
# usage: app-fingerprint.sh
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=.github/scripts/unused-on-macos.sh
source "$scripts/unused-on-macos.sh"
cd "$scripts/../.."

files="$(git ls-files --stage -- . "${used_on_macos[@]}" \
  ':(exclude)checks' \
  ':(exclude,glob).github/scripts/check-*.sh' \
  ':(exclude).github/scripts/swift-checks.sh' \
  ':(exclude).github/scripts/cask.sh' \
  ':(exclude).github/scripts/sign-update.sh' \
  ':(exclude).github/scripts/verify-update.sh' \
  ':(exclude).github/workflows/_verify.yml' \
  ':(exclude).github/workflows/ci.yml')"
git hash-object --stdin <<<"$files"

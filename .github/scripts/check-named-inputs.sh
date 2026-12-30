#!/usr/bin/env bash
# Stops check-named.yml, before a Mac is asked for, when what it was started
# with cannot be run. Whether each name is that of a check is known only on a
# Mac, which lists them (check-named.sh).
#
# usage: check-named-inputs.sh <names> <times> <macOS>
set -euo pipefail

names="$1"
times="$2"
macos="$3"

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

[[ "$names" == *[![:space:]]* ]] || fail "checks names no check"
if [[ "$names" =~ (^|[[:space:]/])Update(/|[[:space:]]|$) ]]; then
  fail "the checks of Update need an old Hako, which only CI builds: mark the pull request ready to run them"
fi
if [[ "$names" =~ (^|[[:space:]/])Load(/|[[:space:]]|$) ]]; then
  fail "Load measures and checks nothing: start load.yml instead"
fi
[[ "$times" =~ ^[1-9][0-9]?$ ]] || fail "times is to be a whole number from 1 to 99, not \"$times\""
[[ "$macos" == 26 || "$macos" == 27 ]] || fail "macos is to be 26 or 27, not \"$macos\""
echo "ok: to run in $times rounds on macOS $macos: $names"

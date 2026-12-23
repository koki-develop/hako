#!/usr/bin/env bash
# A probe, not for merge (DEV-416): runs the checks of copying with the app of
# before the fix, or with the one just built.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1

# Runs a command for so many seconds at most.
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

# Runs one check, and prints what it says as it goes.
one() {
  local limit=$1 name=$2 progress
  progress="$(mktemp -d)/progress.txt"
  echo "--- $name ($(date +%T))"
  HAKO_CHECKS_PROGRESS="$progress" at_most "$limit" swift test --package-path checks \
    -c release --skip-build --no-parallel --filter "Checks/Copying/$name" >"$progress.out" 2>&1
  echo "--- $name ended with $? ($(date +%T))"
  grep -E "✔ Test|✘|recorded an issue|Test run|error:" "$progress.out"
  cat "$progress" 2>/dev/null
}

case "$1" in
before)
  sw_vers
  swift build --package-path checks -c release --build-tests 2>&1 | tail -n 3
  mkdir mounted
  hdiutil attach -readonly -nobrowse -mountpoint mounted before/*.dmg >/dev/null
  export HAKO_APP="$PWD/mounted/Hako.app"
  one 120 hanging
  ;;
after)
  HAKO_APP="$PWD/$(echo src-tauri/target/release/bundle/macos/*.app)"
  export HAKO_APP
  for name in hanging lateAndSlow textEdit finder allowed browser; do
    one 60 "$name"
  done
  one 60 hanging
  ;;
esac
exit 0

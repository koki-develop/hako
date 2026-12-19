#!/usr/bin/env bash
# Checks that the Swift mise.toml gives Linux is the version of the swift that
# the Xcode of CI has, so that the pre-commit hook formats the Swift checks on
# Linux as CI does. Run on macOS with DEVELOPER_DIR set, from the root of the
# repository, with mise on the PATH.
set -euo pipefail

want="$(mise config get -f mise.toml tools.swift.version)"
have="$(swift --version 2>/dev/null | sed -n 's/.*Swift version \([0-9][0-9.]*\).*/\1/p' | head -n 1)"

if [ -z "$have" ]; then
  echo "FAILED: could not read the version of swift" >&2
  exit 1
fi
# swift prints a release x.y.0 as x.y, and mise.toml names it x.y.0.
case "$have" in
  *.*.*) ;;
  *) have="$have.0" ;;
esac
if [ "$want" != "$have" ]; then
  echo "FAILED: mise.toml gives Linux Swift $want, and the Xcode of CI has Swift $have." >&2
  echo "Change them together: the version of swift in mise.toml and DEVELOPER_DIR in .github/workflows/_verify.yml." >&2
  exit 1
fi
echo "Swift $have in Xcode and in mise.toml"

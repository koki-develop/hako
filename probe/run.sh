#!/usr/bin/env bash
# A probe, not for merge: when the lines of `swift test` come out of a pipe.
set -uo pipefail
cd "$(dirname "$0")" || exit 1

sw_vers -productVersion
swift --version 2>&1 | head -2
swift build -c release --build-tests 2>&1 | tail -1
type -a stdbuf script
man setbuf | col -b | grep -n -B2 -A22 STDBUF | head -60
run=(swift test -c release --skip-build --no-parallel --filter Slow)

# Puts the seconds since the start before each line.
stamp() {
  python3 -uc 'import sys, time
start = time.time()
for line in iter(sys.stdin.readline, ""):
    print("  %4.1f %r" % (time.time() - start, line), flush=True)'
}
part() { echo "--- $*"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

for turn in 1 2 3; do
  part "$turn plain"
  at_most 30 "${run[@]}" 2>/dev/null | stamp | grep -E 'one|two|run with'
  part "$turn NSUnbufferedIO"
  NSUnbufferedIO=YES at_most 30 "${run[@]}" 2>/dev/null | stamp | grep -E 'one|two|run with'
done
part "STDBUF1=L, which setbuf(3) names"
STDBUF1=L at_most 30 "${run[@]}" 2>/dev/null | stamp | grep -E 'one|two|run with'
part "a pseudo terminal"
at_most 30 script -q /dev/null "${run[@]}" </dev/null 2>/dev/null | stamp | grep -E 'one|two|run with'
part "all of what NSUnbufferedIO writes, with a test that fails to be found"
NSUnbufferedIO=YES at_most 30 "${run[@]}" 2>&1 | stamp
exit 0

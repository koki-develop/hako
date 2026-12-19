#!/usr/bin/env bash
set -uo pipefail
dir="$(mktemp -d)"
swiftc -O probe/flash.swift -o "$dir/flash"
swiftc -O probe/capture.swift -o "$dir/capture"
sw_vers
"$dir/capture" 240 >"$dir/capture.log" 2>&1 &
cap=$!
sleep 4
"$dir/flash" >"$dir/flash.log" 2>&1
sleep 1
kill "$cap" 2>/dev/null
sort -s -k1,1 "$dir/capture.log" "$dir/flash.log" | awk '
  / frame / { c = $NF; if (c == prev) { n++; next } if (prev != "") print "   ... " prev " x" n; prev = c; n = 1; print; next }
  { print }
  END { print "   ... " prev " x" n }'

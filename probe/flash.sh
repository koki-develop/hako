#!/usr/bin/env bash
set -uo pipefail
dir="$(mktemp -d)"
swiftc -O probe/flash.swift -o "$dir/flash"
swiftc -O probe/frames.swift -o "$dir/frames"
sw_vers
date +%s.%N
screencapture -v -V 200 -x "$dir/screen.mov" &
rec=$!
sleep 2
echo "recording started near $(date +%s.%N)"
"$dir/flash"
wait "$rec"
ls -la "$dir"
"$dir/frames" "$dir/screen.mov"

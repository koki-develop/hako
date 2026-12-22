#!/usr/bin/env bash
# A probe, not for merge (DEV-380).
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers
swiftc -O probe.swift -o probe 2>&1 | grep -v warning | head -20
for a in A B; do
  mkdir -p "$a.app/Contents/MacOS"; cp probe "$a.app/Contents/MacOS/probe$a"
  cat > "$a.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.probe.$a</string><key>CFBundleExecutable</key><string>probe$a</string><key>CFBundleName</key><string>Probe$a</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$a.app" 2>/dev/null
done
for a in A B; do
  : > "$PWD/$a.log"; : > "$PWD/$a.cmd"
  open -n "$PWD/$a.app" --args serve "$PWD/$a.log" "$PWD/$a.cmd" &
done
./probe drive "$PWD"
pkill -x probeA; pkill -x probeB
exit 0

#!/bin/bash
# Makes the apps and presses the keys.
set -euo pipefail
cd "$(dirname "$0")"
swiftc -swift-version 5 -O main.swift -o probe
app() { # name, identifier
  local contents="$HOME/Applications/$1.app/Contents"
  mkdir -p "$contents/MacOS"
  cp probe "$contents/MacOS/$1"
  /usr/libexec/PlistBuddy -c "Add CFBundleExecutable string $1" -c "Add CFBundleIdentifier string $2" \
    -c "Add CFBundleName string $1" -c "Add CFBundlePackageType string APPL" "$contents/Info.plist" >/dev/null
  codesign --force --sign - "$HOME/Applications/$1.app"
}
app ProbeAgent com.example.ProbeAgent
app ProbeOne com.example.ProbeOne
app ProbeTwo com.example.ProbeTwo
app ProbeTwin com.example.ProbeTwo
./probe drive
log show --last 10m --predicate 'eventMessage CONTAINS "probe:"' --style compact | tail -60
screencapture -x "$HOME/probe.png" || true

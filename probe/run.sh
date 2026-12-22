#!/usr/bin/env bash
# A probe, not for merge (DEV-380).
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers
sdk="$(xcrun --show-sdk-path)"
H="$sdk/System/Library/Frameworks/Carbon.framework/Frameworks/HIToolbox.framework/Headers"
echo "=== headers"
awk '/RegisterEventHotKey\(\)/{p=1} p{print} /UnregisterEventHotKey\(EventHotKeyRef/{exit}' "$H/CarbonEvents.h" | head -90
grep -n -B12 -A4 "kEventHotKeyExclusive" "$H/CarbonEvents.h" | head -60
grep -n -B6 -A3 "eventHotKeyExistsErr\|eventHotKeyInvalidErr" "$H/CarbonEventsCore.h" | head -40
awk '/ \*  CopySymbolicHotKeys\(\)/{p=1} p{print} /GetSymbolicHotKeyMode\(/{exit}' "$H/CarbonEvents.h" | head -170
swiftc -O probe.swift -o probe 2>&1 | grep -v warning | head -20
for a in A B; do
  mkdir -p "$a.app/Contents/MacOS"; cp probe "$a.app/Contents/MacOS/probe$a"
  cat > "$a.app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.probe.$a</string><key>CFBundleExecutable</key><string>probe$a</string><key>CFBundleName</key><string>Probe$a</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$a.app" 2>/dev/null
done
start() { # app commands...
  local a="$1"; shift; : > "$PWD/$a.log"
  open -n "$PWD/$a.app" --args serve "$PWD/$a.log" "$@"
  for _ in $(seq 50); do grep -q READY "$a.log" && break; sleep 0.1; done
  sleep 0.7
}
stop() { pkill -x "probe$1"; sleep 0.4; }
press() { ./probe press "$1" "$2"; sleep 0.8; }
show() { for a in "$@"; do echo "--- $a"; cat "$a.log"; done; }

echo "=== symbolic hot keys"; ./probe symbolic
echo "=== override domain"; defaults read com.apple.symbolichotkeys 2>&1 | head -40

echo "=== T1 A holds with options 0"
start A reg:40:cot:0; start B try:40:cot:0 try:40:cot:1 reg:40:cot:0; press 40 cot; show A B; stop A; stop B
echo "=== T2 A holds exclusively"
start A reg:40:cot:1; start B try:40:cot:0 try:40:cot:1 reg:40:cot:0; press 40 cot; show A B; stop A; stop B
echo "=== T2b nobody holds; same process twice; modifiers alone"
start B try:40:cot:0 try:40:cot:1 reg:40:cot:0 reg:40:cot:0 try:40:cot:1 try:0:o:0 try:0:os:0 try:0:s:0 try:0::0 try:96::0 try:96:s:0 try:49:o:1; show B; stop B
echo "=== T3 register the system's own"
start B symtry:0 symtry:1; show B; stop B
echo "=== T4 A registers cmd+space, who gets it"
start A reg:49:c:0; press 49 c; ./probe windows; show A; press 53 ""; stop A

keys() { for k in "49 o" "49 c" "40 cot" "126 t" "12 c" "4 c" "0 o" "96 " "53 " "48 " "33 c" "102 c" "48 c" "20 cs"; do
  read -r -a w <<<"$k"; set -- "${w[@]}"; echo "press $1 ${2:-}" >> B.log; press "$1" "${2:-}"; ./probe windows >> B.log; done; }
echo "=== T5 the window in front, nothing else"; start B window:consume; keys; show B; stop B; press 53 ""
echo "=== T5b the page alone"; start B window; press 49 o; press 0 o; press 12 c; show B; stop B
echo "=== T6 the window, with hot keys disabled"; start B window:consume push:1; keys; show B; stop B; press 53 ""
echo "=== T7 the window, holding the system's own"; start B symreg:0 window:consume; keys; show B; stop B; press 53 ""
echo "=== T8 the window, another app holds the key"; start A reg:40:cot:0; start B window:consume; press 40 cot; show A B; stop B
start B window:consume push:1; press 40 cot; echo "with hot keys disabled"; show A B; stop B
start B window:consume reg:40:cot:0; press 40 cot; echo "with the same key registered"; show A B; stop B; stop A
exit 0

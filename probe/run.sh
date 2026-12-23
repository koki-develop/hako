#!/usr/bin/env bash
# A probe, not for merge: where Discord runs from, and what macOS says of it.
# shellcheck disable=SC2009,SC2010,SC2012
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=420 # seconds for all of it, less than timeout-minutes in probe.yml

sw_vers
swiftc -O -swift-version 5 main.swift -o prog 2>&1 | grep error:
[[ -x prog ]] || exit 1
p="$PWD/prog"
w=$(mktemp -d)
support="$HOME/Library/Application Support"

part() { echo "--- $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
identifier() { /usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$1/Contents/Info.plist" 2>&1; }
about() {
  echo "  $1: $(identifier "$1") $(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist" 2>&1) $(du -sm "$1" | cut -f1) MB, $(codesign -dv "$1" 2>&1 | grep -E '^(Identifier|TeamIdentifier)' | tr '\n' ' ')"
}
install() { # name, address
  at_most 90 curl -fsSL -o "$w/$1.dmg" "$2" || return 1
  at_most 40 hdiutil attach -nobrowse -readonly -mountpoint "$w/$1" "$w/$1.dmg" </dev/null >/dev/null || return 1
  ls "$w/$1"
  at_most 60 ditto "$w/$1/$1.app" "/Applications/$1.app"
}
make() { # place, identifier
  mkdir -p "$1/Contents/MacOS"
  cp "$p" "$1/Contents/MacOS/run"
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>$2</string><key>CFBundleName</key><string>Tool</string>
<key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P
  codesign --force --sign - "$1" 2>/dev/null
}

measure() {
  part "Discord as it is downloaded"
  install Discord "https://discord.com/api/download?platform=osx" || echo "  not installed"
  about /Applications/Discord.app
  "$p" places com.hnc.Discord
  hdiutil detach "$w/Discord" -force >/dev/null
  "$p" places com.hnc.Discord

  part "Discord, the first start"
  open /Applications/Discord.app
  at_most 110 "$p" watch discord 75
  about /Applications/Discord.app
  ls -la "$support/discord" 2>&1 | head -30
  while IFS= read -r app; do about "$app"; done < <(find "$support/discord" -maxdepth 3 -name "*.app" -prune 2>/dev/null)
  ls /Applications/Discord.app/Contents/Resources | grep -v lproj | head -20
  cat /Applications/Discord.app/Contents/Resources/launcher.conf 2>/dev/null | head -20
  "$p" places com.hnc.Discord
  ps -axo pid,ppid,command | grep -i "discord" | grep -v grep | cut -c1-200

  part "quit"
  at_most 30 "$p" quit com.hnc.Discord
  at_most 20 "$p" watch discord 8

  part "the second start, and quit again"
  open /Applications/Discord.app
  at_most 40 "$p" watch discord 20
  at_most 30 "$p" quit com.hnc.Discord
  at_most 20 "$p" watch discord 6

  part "the third start, and force"
  open /Applications/Discord.app
  at_most 40 "$p" watch discord 15
  at_most 30 "$p" force com.hnc.Discord
  at_most 20 "$p" watch discord 8

  part "Tool replaced while it runs"
  id=com.example.hakoprobe
  make "$HOME/Applications/Tool.app" $id
  open "$HOME/Applications/Tool.app"
  sleep 2
  mkdir -p "$HOME/Library/Caches/old"
  mv "$HOME/Applications/Tool.app" "$HOME/Library/Caches/old/Tool.app"
  make "$HOME/Applications/Tool.app" $id
  sleep 1
  at_most 10 "$p" running $id
  rm -rf "$HOME/Library/Caches/old"
  sleep 1
  at_most 10 "$p" running $id
  pkill -9 -x run

  part "Minecraft"
  install Minecraft "https://launcher.mojang.com/download/Minecraft.dmg" || echo "  not installed"
  about /Applications/Minecraft.app
  open /Applications/Minecraft.app
  at_most 60 "$p" watch minecraft 40
  "$p" places com.mojang.minecraftlauncher
  part "end"
}

measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  pkill -9 -x prog
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

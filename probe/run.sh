#!/usr/bin/env bash
# A probe, not for merge (DEV-408): films the icon in the menu bar while it moves.
set -uo pipefail
sw_vers
out="$RUNNER_TEMP/out"
mkdir -p "$out"
swiftc -O probe/film.swift -o "$out/../film" &
swiftc -O probe/click.swift -o "$out/../click" &
app=/Applications/Hako.app
rm -rf "$app"
cp -R src-tauri/target/release/bundle/macos/Hako.app "$app"
codesign -s - -f "$app"
wait
cd "$out/.." || exit 1
where() {
  osascript -e 'tell application "System Events" to tell process "hako" to get {position, size} of menu bar item 1 of menu bar 2' | tr -d ' '
}
# <name> <seconds to film> <the argument>
scene() {
  pkill -x hako
  sleep 1
  open -g "$app" --args --login "$3"
  sleep 6
  local x y w h
  IFS=, read -r x y w h <<<"$(where)"
  echo "$1: the icon is at $x,$y, $w x $h"
  ps -axo time,comm | awk "/hako|WindowServer/"
  ./film "$((x - 60))" 0 "$((w + 120))" 40 "$2" "$out/$1.film" &
  local film=$!
  if [[ "$1" == menu ]]; then
    sleep 5.5
    ./click "$((x + w / 2))" "$((y + h / 2))"
    screencapture -x "$out/menu.png"
    sleep 1.5
    ./click esc
  fi
  wait "$film"
  ps -axo time,comm | awk "/hako|WindowServer/"
  echo "after: $(where)"
}
defaults read com.apple.universalaccess reduceMotion
defaults write com.apple.universalaccess reduceMotion -bool false
scene quick 9 --probe=200
scene again 9 --probe=200
scene third 9 --probe=200
scene menu 13 --probe-fail=5000
defaults write com.apple.universalaccess reduceMotion -bool true
scene calm 9 --probe-fail=200
grep -E "probe|started" ~/Library/Logs/me.koki.hako/*.log
cd "$out" && tar cz ./* | base64 | fold -w 2000 | sed 's/^/TARPART /'

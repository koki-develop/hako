#!/usr/bin/env bash
# A probe, not for merge: what is left when the cask is zapped while Hako does
# not quit.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=480 # seconds for all of it, less than timeout-minutes in probe.yml

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
id=me.koki.hako
prefs="$HOME/Library/Preferences/$id.plist"
app=/Applications/Hako.app
logs="$HOME/Library/Logs/$id"

part() { echo; echo "##### $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
pids() { pgrep -fl "^$app/Contents/MacOS/" | tr '\n' ';'; }
look() {
  local file="no file"
  [[ -e "$prefs" ]] && file="$(plutil -convert json -o - "$prefs" 2>&1 | head -c 300)"
  echo "LOOK $1 | file: $file | defaults: $(defaults read "$id" 2>&1 | tr -s '\n ' ' ' | head -c 300) | processes: $(pids)"
}
record() {
  echo "RECORD $1"
  tail -n 25 "$logs"/*.log 2>&1 | grep -vE 'drawn|icon' | tail -n 25
}
start() {
  xattr -dr com.apple.quarantine "$app"
  open "$app"
  for _ in $(seq 1 100); do
    [[ -n "$(pids)" ]] && break
    sleep 0.1
  done
  sleep 5
}
press() { # Control+Option+Space
  at_most 10 osascript -e 'tell application "System Events" to key code 49 using {control down, option down}'
  sleep 1
}
clean() {
  pkill -f "^$app/Contents/MacOS/"
  at_most 60 brew uninstall --cask --force "$1" >/dev/null 2>&1
  defaults delete "$id" >/dev/null 2>&1
  rm -rf "$prefs" "$HOME/Library/Application Support/$id" "$logs"
  sleep 1
}

measure() {
  local tap=probe/local dir real
  brew tap koki-develop/tap 2>&1 | tail -1
  brew trust --cask koki-develop/tap/hako 2>&1 | tail -1
  real="$(brew --repository koki-develop/tap)/Casks/hako.rb"
  brew tap-new --no-git "$tap" >/dev/null 2>&1
  dir="$(brew --repository "$tap")"
  mkdir -p "$dir/Casks"

  part "settings Hako wrote itself, and tccutil first, with the cask of the tap"
  at_most 120 brew install --cask koki-develop/tap/hako 2>&1 | tail -1
  # What the second hotkey is at first (Shift+Command+V), given to the launcher.
  defaults write "$id" launcherHotkey -string '{"key":9,"shift":true,"command":true}'
  start
  sleep 20
  look "Hako kept a setting itself"
  tccutil reset All "$id"
  at_most 90 brew uninstall --cask --zap koki-develop/tap/hako 2>&1 | grep -iE 'quit|warning|error|Preferences'
  look "zapped"
  at_most 120 brew install --cask koki-develop/tap/hako 2>&1 | tail -1
  start
  look "installed and started again"
  record "after the start"
  clean koki-develop/tap/hako

  part "Hako is not asked to quit (the cask without its uninstall quit)"
  grep -v 'uninstall quit:' "$real" >"$dir/Casks/hako.rb"
  at_most 120 brew install --cask "$tap/hako" 2>&1 | tail -1
  mkdir -p "$HOME/Library/Application Support/$id"
  : >"$HOME/Library/Application Support/$id/hako.db" # Not the first start.
  defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'
  start
  look "running"
  tccutil reset All "$id"
  at_most 90 brew uninstall --cask --zap "$tap/hako" 2>&1 | grep -iE 'quit|warning|error|Preferences'
  look "zapped"
  at_most 120 brew install --cask "$tap/hako" 2>&1 | tail -1
  look "installed again"
  start
  look "opened again"
  press
  record "of the installed one"
  echo "RECORD in the Trash"
  tail -n 12 "$HOME"/.Trash/me.koki.hako*/*.log 2>&1 | tail -n 40
  at_most 15 osascript -e "tell application id \"$id\" to quit"
  sleep 3
  look "the old one quit"
  start
  look "a new one started"
  record "of the new one"
  clean "$tap/hako"

  part "nobody allows brew to have Hako quit"
  at_most 120 brew install --cask koki-develop/tap/hako 2>&1 | tail -1
  defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'
  start
  sudo tccutil reset AppleEvents
  tccutil reset AppleEvents
  at_most 75 brew uninstall --cask --zap koki-develop/tap/hako 2>&1 | tail -25
  look "zapped"
  part "end"
}

sw_vers
measure &
job=$!
(
  sleep "$LIMIT"
  echo "--- out of time"
  kill -9 "$job"
) &
dog=$!
wait "$job"
kill "$dog" 2>/dev/null
exit 0

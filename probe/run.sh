#!/usr/bin/env bash
# A probe, not for merge: zapping the cask while Hako hangs, without its login
# item in the cask, and while nobody answers the permission that takes.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=660 # seconds for all of it, less than timeout-minutes in probe.yml

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
id=me.koki.hako
prefs="$HOME/Library/Preferences/$id.plist"
app=/Applications/Hako.app
logs="$HOME/Library/Logs/$id"
old="$HOME/Library/LaunchAgents/Hako.plist"
w=$(mktemp -d)

part() { echo; echo "##### $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
pids() { pgrep -f "^$app/Contents/MacOS/" | tr '\n' ' '; }
look() {
  local file="no file"
  [[ -e "$prefs" ]] && file="there is a file"
  echo "LOOK $1 | $file | defaults: $(defaults read "$id" 2>&1 | tr -s '\n ' ' ' | head -c 160) | processes: $(pids)| app: $([[ -e "$app" ]] && echo there || echo gone)"
}
login() {
  echo "LOGIN $1 | $(at_most 10 osascript -e 'tell application "System Events" to get the name of every login item' 2>&1) | sfltool: $(sudo -n sfltool dumpbtm 2>/dev/null </dev/null | grep -iE 'Disposition|Name:' | grep -iA1 'name: hako' | tr -s '\n\t ' ' ')"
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
install() { at_most 120 brew install --cask "$1" 2>&1 | tail -1; }
# Zaps it, and says how long that took.
zap() {
  local from=$SECONDS
  at_most "$2" brew uninstall --cask --zap "$1" >"$w/zap.log" 2>&1
  echo "ZAP exit $? after $((SECONDS - from)) s"
  grep -iE 'quit|signal|warning|error|login item|Preferences|script' "$w/zap.log" | grep -v 'library/homebrew' | head -14
}
choose() { defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'; }
# A file of an older Hako, which Hako takes over: it registers itself.
at_login() {
  mkdir -p "$(dirname "$old")"
  plutil -create xml1 "$old"
  plutil -insert Label -string Hako "$old"
  plutil -insert ProgramArguments -json "[\"$app/Contents/MacOS/hako\", \"--login\"]" "$old"
  plutil -insert RunAtLoad -bool true "$old"
}
clean() {
  pkill -9 -f "^$app/Contents/MacOS/"
  at_most 60 brew uninstall --cask --force "$1" >/dev/null 2>&1
  defaults delete "$id" >/dev/null 2>&1
  rm -rf "$prefs" "$HOME/Library/Application Support/$id" "$logs" "$app"
  sleep 1
}

measure() {
  local tap=probe/local hako=koki-develop/tap/hako dir real pid
  brew tap koki-develop/tap 2>&1 | tail -1
  brew trust --cask "$hako" 2>&1 | tail -1
  real="$(brew --repository koki-develop/tap)/Casks/hako.rb"
  brew tap-new --no-git "$tap" >/dev/null 2>&1
  dir="$(brew --repository "$tap")"
  mkdir -p "$dir/Casks"

  part "Hako hangs, with the cask of the tap"
  install "$hako"
  choose
  start
  pid="$(pids)"
  kill -STOP "${pid% }"
  zap "$hako" 150
  look "zapped"
  install "$hako"
  look "installed again"
  kill -CONT "${pid% }"
  sleep 3
  look "the old one goes on"
  clean "$hako"

  part "Hako hangs, with signals in the cask"
  sed 's/^  uninstall quit: "me.koki.hako"$/  uninstall quit:   "me.koki.hako",\n            signal: [\n              ["TERM", "me.koki.hako"],\n              ["KILL", "me.koki.hako"],\n            ]/' "$real" >"$dir/Casks/hako.rb"
  grep -A6 'uninstall quit' "$dir/Casks/hako.rb"
  brew style --cask "$tap/hako" 2>&1 | tail -12
  install "$tap/hako"
  choose
  start
  pkill -STOP -f "^$app/Contents/MacOS/"
  zap "$tap/hako" 150
  look "zapped"
  clean "$tap/hako"

  part "TERM alone, and a zap that needs no signal"
  install "$tap/hako"
  choose
  start
  pkill -TERM -f "^$app/Contents/MacOS/"
  sleep 1
  look "after TERM"
  start
  zap "$tap/hako" 90
  look "zapped"
  clean "$tap/hako"

  part "without the login item in the cask"
  sed 's/^  zap login_item: "Hako",$/  zap/; s/^      trash:      \[/      trash: [/' "$real" | perl -0pe 's/zap\n\s+trash:/zap trash:/' >"$dir/Casks/hako.rb"
  grep -A2 '^  zap' "$dir/Casks/hako.rb"
  install "$tap/hako"
  at_login
  start
  login "on"
  zap "$tap/hako" 90
  login "zapped"
  sleep 20
  login "20 s later"
  install "$tap/hako"
  start
  login "installed again"
  clean "$tap/hako"
  at_most 10 osascript -e 'tell application "System Events" to delete every login item whose name is "Hako"'

  part "nobody answers the permission, with the cask of the tap"
  install "$hako"
  choose
  at_login
  start
  login "on"
  sudo tccutil reset AppleEvents
  tccutil reset AppleEvents
  zap "$hako" 290
  look "zapped"
  echo "LOGIN sfltool: $(sudo -n sfltool dumpbtm 2>/dev/null </dev/null | grep -iE 'Disposition|Name:' | grep -iA1 'name: hako' | tr -s '\n\t ' ' ')"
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

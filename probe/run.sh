#!/usr/bin/env bash
# A probe, not for merge: ways to see the settings macOS goes on giving, and Hako
# with a cask that deletes them. Each cask runs on a Mac of CI that is thrown away.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
work="$(mktemp -d)"
prefs="$HOME/Library/Preferences"
sw_vers
clang -fobjc-arc -framework Foundation -o "$work/settings" settings.m || exit 1
app() { # <identifier>: gives the program in an app of its own
  local at="$work/$1.app/Contents"
  mkdir -p "$at/MacOS"
  cp "$work/settings" "$at/MacOS/settings"
  plutil -create xml1 "$at/Info.plist"
  plutil -insert CFBundleIdentifier -string "$1" "$at/Info.plist"
  plutil -insert CFBundleExecutable -string settings "$at/Info.plist"
  plutil -insert CFBundlePackageType -string APPL "$at/Info.plist"
  codesign -s - -f "$work/$1.app" 2>/dev/null
  echo "$at/MacOS/settings"
}
jxa() {
  osascript -l JavaScript -e 'ObjC.import("Foundation")' \
    -e "\$.NSUserDefaults.alloc.initWithSuiteName(\"$1\").stringForKey(\"launcherHotkey\").js || \"-\"" 2>&1
}
try() { # <number> <what looks first>
  local id="me.koki.probe$1" program first
  program="$(app "$id")"
  "$program" write old 3
  "$work/settings" trash "$prefs/$id.plist" >/dev/null
  sleep 2
  case "$2" in
  jxa) first="$(jxa "$id")" ;;
  defaults-read) first="$(defaults read "$id" launcherHotkey 2>/dev/null || echo -)" ;;
  defaults-find) first="$(defaults find launcherHotkey 2>/dev/null | grep -c "$id")" ;;
  nothing) first="" ;;
  esac
  echo "$2 first=$first app=$("$program" read)" >"$work/result.$1"
}
number=0
for first in jxa defaults-read defaults-find nothing; do
  for _ in 1 2 3 4 5 6; do
    number=$((number + 1))
    try "$number" "$first" &
  done
done
wait
cat "$work"/result.* | sort | uniq -c

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
id=me.koki.hako
hako=/Applications/Hako.app
logs="$HOME/Library/Logs/$id"
curl -fsSL -o /tmp/Hako.dmg https://github.com/koki-develop/hako/releases/download/v0.8.0/Hako_0.8.0_aarch64.dmg

echo "##### check-cask.sh, the cask without the script: is to fail ($(date +%T))"
old/check-cask.sh /tmp/Hako.dmg 2>&1 | grep -E '^(ok|FAILED)|did not quit|Signalling|script|offense'
echo "exit ${PIPESTATUS[0]}"
pkill -9 -f '^/Applications/Hako.app/Contents/MacOS/'
defaults delete "$id" 2>/dev/null
echo "##### check-cask.sh, the new cask ($(date +%T))"
new/check-cask.sh /tmp/Hako.dmg 2>&1 | grep -E '^(ok|FAILED)|did not quit|Signalling|script|offense'
echo "exit ${PIPESTATUS[0]}"

echo "##### Hako with the new cask ($(date +%T))"
start() {
  xattr -dr com.apple.quarantine "$hako"
  mkdir -p "$HOME/Library/Application Support/$id"
  : >>"$HOME/Library/Application Support/$id/hako.db" # Not the first start.
  open "$hako"
  sleep 6
}
pressed() { # Whether Control+Option+Space, the old hotkey, opens the launcher.
  local before after
  before="$(cat "$logs"/*.log | grep -c 'hotkey of the launcher was pressed')"
  osascript -e 'tell application "System Events" to key code 49 using {control down, option down}'
  sleep 1
  after="$(cat "$logs"/*.log | grep -c 'hotkey of the launcher was pressed')"
  if ((after > before)); then echo yes; else echo no; fi
}
brew tap-new --no-git probe/local >/dev/null 2>&1
dir="$(brew --repository probe/local)"
mkdir -p "$dir/Casks"
new/cask.sh 0.8.0 "$(shasum -a 256 /tmp/Hako.dmg | cut -d ' ' -f 1)" file:///tmp/Hako.dmg >"$dir/Casks/hako.rb"
for _ in 1 2 3; do
  brew install --cask probe/local/hako 2>&1 | tail -1
  defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'
  start
  echo "chosen: old hotkey works: $(pressed)"
  brew uninstall --cask --zap probe/local/hako 2>&1 | grep -iE 'quit|script|domain|warning|error|Preferences'
  brew install --cask probe/local/hako 2>&1 | tail -1
  start
  echo "HAKO after the zap: old hotkey works: $(pressed)"
  brew uninstall --cask --zap probe/local/hako >/dev/null 2>&1
done
echo "##### nobody chose anything ($(date +%T))"
brew install --cask probe/local/hako 2>&1 | tail -1
brew uninstall --cask --zap probe/local/hako
echo "zap ended with $?"
echo "##### without --zap the settings stay ($(date +%T))"
brew install --cask probe/local/hako 2>&1 | tail -1
defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'
brew uninstall --cask probe/local/hako 2>&1 | grep -iE 'script|domain'
echo "kept: $(jxa "$id")"
echo "##### end ($(date +%T))"
exit 0

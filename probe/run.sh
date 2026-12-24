#!/usr/bin/env bash
# A probe, not for merge: whether an app started again reads settings whose file
# was moved to the Trash, by how long after. Nothing asks for the settings in
# between, `defaults` neither.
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
try() { # <number> <way> <seconds from writing to removing> <seconds from removing to reading>
  local id="me.koki.probe$1" way="$2" kept="$3" gone="$4" program file on_disk result
  program="$(app "$id")"
  file="$prefs/$id.plist"
  "$program" write old "$kept"
  on_disk="$([[ -e "$file" ]] && echo yes || echo no)"
  case "$way" in
  trash) "$work/settings" trash "$file" >/dev/null ;;
  rm) rm -f "$file" ;;
  delete) defaults delete "$id" 2>/dev/null; "$work/settings" trash "$file" >/dev/null ;;
  esac
  sleep "$gone"
  result="$("$program" read)"
  sleep 1
  echo "$way kept=$kept gone=$gone on_disk=$on_disk read=$result again=$("$program" read) file_now=$([[ -e "$file" ]] && echo yes || echo no) defaults_read=$(defaults read "$id" launcherHotkey 2>/dev/null || echo -) defaults_find=$(defaults find launcherHotkey 2>/dev/null | grep -c "$id")" >"$work/result.$1"
}

echo "##### all at the same time ($(date +%T))"
number=0
for way in trash rm delete; do
  for kept in 0 2 13 40; do
    for gone in 0 2 10 31 90; do
      for _ in 1 2; do
        number=$((number + 1))
        try "$number" "$way" "$kept" "$gone" &
      done
    done
  done
done
wait
cat "$work"/result.* | sort -V
echo "read the old one: $(cat "$work"/result.* | grep -c 'read=old')"

echo "##### one at a time ($(date +%T))"
for gone in 0 3 31; do
  number=$((number + 1))
  try "$number" trash 13 "$gone"
  cat "$work/result.$number"
done

echo "##### Hako ($(date +%T))"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
id=me.koki.hako
hako=/Applications/Hako.app
logs="$HOME/Library/Logs/$id"
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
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
  at_most 10 osascript -e 'tell application "System Events" to key code 49 using {control down, option down}'
  sleep 1
  after="$(cat "$logs"/*.log | grep -c 'hotkey of the launcher was pressed')"
  if ((after > before)); then echo yes; else echo no; fi
}
brew tap koki-develop/tap 2>&1 | tail -1
brew trust --cask koki-develop/tap/hako 2>&1 | tail -1
for gone in 0 20 0; do
  at_most 120 brew install --cask koki-develop/tap/hako 2>&1 | tail -1
  defaults write "$id" launcherHotkey -string '{"key":49,"control":true,"option":true}'
  start
  echo "chosen: old hotkey works: $(pressed)"
  sleep 5
  at_most 90 brew uninstall --cask --zap koki-develop/tap/hako 2>&1 | grep -iE 'quit|warning|error|Preferences'
  zapped="$SECONDS"
  at_most 120 brew install --cask koki-develop/tap/hako 2>&1 | tail -1
  sleep "$gone"
  start
  echo "HAKO $((SECONDS - zapped - 6)) s after the zap: old hotkey works: $(pressed)"
  at_most 60 brew uninstall --cask --zap koki-develop/tap/hako >/dev/null 2>&1
  defaults delete "$id" 2>/dev/null
  sleep 2
done
echo "##### end ($(date +%T))"
exit 0

#!/usr/bin/env bash
# Measures, for the translation of a selection, how other apps answer.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
sw_vers
work="$(mktemp -d)"
swiftc -O -module-name probe -o "$work/probe" probe.swift || exit 1
swiftc -O -module-name keys -o "$work/keys" keys.swift || exit 1
export PROBE_SAY="$work/say" PROBE_LOG="$work/log"
touch "$PROBE_SAY" "$PROBE_LOG" "$work/pressed"
python3 server.py 8123 page.html "$PROBE_LOG" "$PROBE_SAY" &
server=$!
url() { echo "http://127.0.0.1:8123/?app=$1"; }

# The process of an app, once it is there.
pid_of() {
  local pid=""
  for _ in {1..60}; do
    pid="$(pgrep -xo "$1")" && break
    sleep 0.5
  done
  echo "$pid"
}
probe() { perl -e 'alarm shift; exec @ARGV' "${LIMIT:-150}" "$work/probe" "$@" || echo "== the probe ended with $?"; }
quit() {
  killall "$1" 2>/dev/null
  sleep 2
}
# A page in an app: as it is, then the passing on of the hotkey.
page() {
  local name="$1" process="$2" pid
  pid="$(pid_of "$process")"
  sleep 7
  probe page "$pid" "$name"
  [[ "$name" == Electron || "$name" == Chrome ]] && probe keys-page "$pid" "$name"
  quit "$process"
}

only="${ONLY:-code}"
wants() { [[ " $only " == *" $1 "* ]]; }

if wants keys; then
  "$work/keys" "$work/pressed" &
  sleep 3
  probe keys "$(pid_of keys)" "an app of AppKit" "$work/pressed"
  quit keys
fi
if wants textedit; then
  seq -f 'Line %g. Most people open a new tool.' 1 60 >"$work/text.txt"
  open -a TextEdit "$work/text.txt"
  sleep 4
  probe textedit "$(pid_of TextEdit)" TextEdit
  quit TextEdit
fi
if wants finder; then
  mkdir "$work/folder"
  touch "$work/folder/a file.txt"
  open -R "$work/folder/a file.txt"
  sleep 4
  probe native "$(pid_of Finder)" "Finder, a file selected"
  osascript -e 'tell application "Finder" to close windows' 2>/dev/null
fi
if wants safari; then
  open -a Safari "$(url Safari)"
  page Safari Safari
fi
if wants chrome; then
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --user-data-dir="$work/chrome" --no-first-run \
    --no-default-browser-check --use-mock-keychain "$(url Chrome)" >/dev/null 2>&1 &
  page Chrome "Google Chrome"
fi
if wants firefox; then
  mkdir "$work/firefox"
  # Without the pages of the first start, which lie over the one to measure.
  printf 'user_pref("%s", false);\n' browser.preonboarding.enabled browser.aboutwelcome.enabled >"$work/firefox/user.js"
  /Applications/Firefox.app/Contents/MacOS/firefox -profile "$work/firefox" -no-remote "$(url Firefox)" >/dev/null 2>&1 &
  page Firefox firefox
fi
if wants electron; then
  npm install --prefix "$work" --no-audit --no-fund electron@45.8.2 2>&1 | tail -3
  PROBE_URL="$(url Electron)" "$work/node_modules/.bin/electron" --use-mock-keychain "$PWD/electron.cjs" >/dev/null 2>&1 &
  page Electron Electron
fi
if wants code; then
  brew install --cask visual-studio-code 2>&1 | tail -2
  mkdir -p "$work/code/User" "$work/files"
  seq -f 'Line %g. Most people open a new tool.' 1 60 >"$work/files/text.txt"
  echo '{"workbench.startupEditor":"none","security.workspace.trust.enabled":false,"telemetry.telemetryLevel":"off","update.mode":"none","workbench.welcomePage.walkthroughs.openOnInstall":false,"chat.disableAIFeatures":true}' >"$work/code/User/settings.json"
  "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code" --user-data-dir "$work/code" \
    --extensions-dir "$work/extensions" --use-mock-keychain "$work/files/text.txt"
  # macOS asks before it opens what was downloaded, and the first start forgets the file.
  for _ in {1..60}; do
    osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click button "Open" of window 1' && break
    sleep 1
  done
  sleep 15
  pkill -f 'Visual Studio Code.app/Contents/MacOS/'
  sleep 4
  "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code" --user-data-dir "$work/code" \
    --extensions-dir "$work/extensions" --use-mock-keychain "$work/files/text.txt"
  sleep 15
  pid="$(pgrep -fo 'Visual Studio Code.app/Contents/MacOS/')"
  LIMIT=200 probe code "$pid" "VS Code"
  pkill -f 'Visual Studio Code.app'
  sleep 2
fi
kill "$server"

#!/usr/bin/env bash
# A probe, not for merge: whether the settings of Hako are left after the cask
# zaps it, and what removes them.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
LIMIT=840 # seconds for all of it, less than timeout-minutes in probe.yml

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
id=me.koki.hako
plist="$HOME/Library/Preferences/$id.plist"
app=/Applications/Hako.app
chosen='{"key":49,"control":true,"option":true}'
w=$(mktemp -d)

sw_vers
brew --version

part() { echo; echo "##### $* ($(date +%T))"; }
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }

# What macOS says the settings are, and whether there is a file of them.
look() {
  local domain="${2:-$id}" file value
  file="no file"
  [[ -e "$HOME/Library/Preferences/$domain.plist" ]] &&
    file="file of $(stat -f %z "$HOME/Library/Preferences/$domain.plist") bytes: $(plutil -convert json -o - "$HOME/Library/Preferences/$domain.plist" 2>&1 | head -c 200)"
  value="$(defaults read "$domain" 2>&1 | tr -s '\n ' ' ' | head -c 300)"
  echo "LOOK $1 | $file | defaults read: $value"
}

start() {
  xattr -dr com.apple.quarantine "$app"
  open "$app"
  for _ in $(seq 1 100); do
    pgrep -f "^$app/Contents/MacOS/" >/dev/null && break
    sleep 0.1
  done
  sleep 4
}

# Installs the cask, starts Hako, chooses a hotkey, zaps it and installs it again.
round() {
  local cask="$1" what="$2"
  at_most 120 brew install --cask "$cask" 2>&1 | tail -3
  look "$what: installed"
  start
  defaults write "$id" launcherHotkey -string "$chosen"
  look "$what: chosen"
  sleep 3
  at_most 90 brew uninstall --cask --zap "$cask" 2>&1
  look "$what: zapped"
  sleep 10
  look "$what: 10 s later"
  at_most 120 brew install --cask "$cask" 2>&1 | tail -1
  look "$what: installed again"
  start
  look "$what: started again"
}

# Leaves nothing for the next part.
clean() {
  at_most 60 brew uninstall --cask --force "$1" >/dev/null 2>&1
  defaults delete "$id" 2>/dev/null
  rm -rf "$plist" "$HOME/Library/Application Support/$id"
  sleep 1
  look "cleaned"
}

ways() {
  local d f i
  for i in 1 2 3; do
    for way in trash delete delete-trash trash-delete; do
      d="probe.$way.$i"
      f="$HOME/Library/Preferences/$d.plist"
      defaults write "$d" a -string old
      # Written to the file some time after.
      for _ in $(seq 1 50); do [[ -e "$f" ]] && break; sleep 0.1; done
      case "$way" in
      trash) mv "$f" "$w/" ;;
      delete) defaults delete "$d"; echo "exit $?" ;;
      delete-trash) defaults delete "$d"; [[ -e "$f" ]] && mv "$f" "$w/" ;;
      trash-delete) mv "$f" "$w/"; defaults delete "$d"; echo "exit $?" ;;
      esac
      look "$way $i at once" "$d"
    done
  done
  sleep 15
  for i in 1 2 3; do
    for way in trash delete delete-trash trash-delete; do look "$way $i 15 s later" "probe.$way.$i"; done
  done
  defaults delete probe.never
  echo "exit of deleting what is not there: $?"
}

measure() {
  part "ways to remove settings"
  ways

  part "the cask of the tap, as it is"
  brew tap koki-develop/tap 2>&1 | tail -1
  brew trust --cask koki-develop/tap/hako 2>&1 | tail -1
  round koki-develop/tap/hako "tap"
  clean koki-develop/tap/hako

  part "the same cask with the script"
  local tap dir old
  tap=probe/local
  brew tap-new --no-git "$tap" >/dev/null 2>&1
  dir="$(brew --repository "$tap")"
  mkdir -p "$dir/Casks"
  old="$(brew --repository koki-develop/tap)/Casks/hako.rb"
  perl -0pe 's|  zap login_item: "Hako",\n      trash:      \[|  zap login_item: "Hako",\n      script:     {\n        executable:   "/usr/bin/defaults",\n        args:         ["delete", "me.koki.hako"],\n        must_succeed: false,\n      },\n      trash:      [|' "$old" >"$dir/Casks/hako.rb"
  tail -32 "$dir/Casks/hako.rb"
  brew style --cask "$tap/hako" 2>&1 | tail -20
  round "$tap/hako" "script"
  clean "$tap/hako"

  part "zapping when no setting was ever chosen"
  at_most 120 brew install --cask "$tap/hako" 2>&1 | tail -1
  at_most 90 brew uninstall --cask --zap "$tap/hako" 2>&1
  echo "exit $?"

  part "check-cask.sh with the check of the settings: the cask as it is, then the new one"
  # The app of the release is the one a pull request without changes builds.
  curl -fsSL -o "$w/Hako.dmg" https://github.com/koki-develop/hako/releases/download/v0.8.0/Hako_0.8.0_aarch64.dmg
  for which in old new; do
    echo "=== $which"
    at_most 200 "$which/check-cask.sh" "$w/Hako.dmg" 2>&1 | grep -E '^(ok|FAILED|LOOK| |Warning|Error)|launcherHotkey' | tail -40
    echo "exit ${PIPESTATUS[0]}"
    defaults delete "$id" 2>/dev/null
    rm -rf "$HOME/Library/Application Support/$id" "$HOME/Library/Logs/$id"
  done

  part "an older install, updated by itself, then brew upgrade with the new cask"
  local new="$w/new.rb"
  cp "$dir/Casks/hako.rb" "$new"
  cp "$old" "$dir/Casks/hako.rb"
  at_most 120 brew install --cask "$tap/hako" 2>&1 | tail -1
  /usr/libexec/PlistBuddy -c 'Set :CFBundleShortVersionString 9999.0.0' "$app/Contents/Info.plist"
  sed 's/^  version ".*"$/  version "0.8.1"/' "$new" >"$dir/Casks/hako.rb"
  kept() { find "$(brew --caskroom)/hako/.metadata" -name 'hako.*' -exec grep -c defaults {} + ; find "$(brew --caskroom)/hako/.metadata" -name 'hako.*'; }
  echo "before: $(kept)"
  at_most 60 brew upgrade --cask "$tap/hako" 2>&1 | tail -5
  echo "after brew upgrade hako: $(kept)"
  part "end"
}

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

#!/usr/bin/env bash
# A probe, not for merge: whether the check of the cask fails on this macOS without
# the script that deletes the settings, and which cask zaps a Hako that updated
# itself before `brew upgrade`.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
sw_vers
curl -fsSL -o /tmp/Hako.dmg https://github.com/koki-develop/hako/releases/download/v0.8.0/Hako_0.8.0_aarch64.dmg
sum="$(shasum -a 256 /tmp/Hako.dmg | cut -d ' ' -f 1)"
brew tap-new --no-git probe/local >/dev/null 2>&1
dir="$(brew --repository probe/local)"
mkdir -p "$dir/Casks"
echo "##### updated by itself, then brew upgrade ($(date +%T))"
probe/old/cask.sh 0.8.0 "$sum" file:///tmp/Hako.dmg >"$dir/Casks/hako.rb"
brew install --cask probe/local/hako 2>&1 | tail -1
/usr/libexec/PlistBuddy -c 'Set :CFBundleShortVersionString 0.8.1' /Applications/Hako.app/Contents/Info.plist
.github/scripts/cask.sh 0.8.1 "$sum" file:///tmp/Hako.dmg >"$dir/Casks/hako.rb"
defaults write me.koki.hako launcherHotkey -string old
brew upgrade --cask probe/local/hako 2>&1 | tail -3
brew uninstall --cask --zap probe/local/hako 2>&1 | grep -iE 'script|signal|zapping'
echo "left: $(osascript -l JavaScript -e 'ObjC.import("Foundation")' -e '$.NSUserDefaults.alloc.initWithSuiteName("me.koki.hako").stringForKey("launcherHotkey").js || "nothing"')"
brew untap --force probe/local >/dev/null 2>&1
echo "##### the check without the script ($(date +%T))"
probe/old/check-cask.sh /tmp/Hako.dmg 2>&1 | grep -E '^(ok|FAILED)|did not quit|Signalling|Running'
echo "exit ${PIPESTATUS[0]} ($(date +%T))"
exit 0

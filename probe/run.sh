#!/usr/bin/env bash
# A probe, not for merge: zapping a Hako whose user chose nothing, and the checks
# of the cask.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
curl -fsSL -o /tmp/Hako.dmg https://github.com/koki-develop/hako/releases/download/v0.8.0/Hako_0.8.0_aarch64.dmg
brew tap-new --no-git probe/local >/dev/null 2>&1
dir="$(brew --repository probe/local)"
mkdir -p "$dir/Casks"
.github/scripts/cask.sh 0.8.0 "$(shasum -a 256 /tmp/Hako.dmg | cut -d ' ' -f 1)" file:///tmp/Hako.dmg >"$dir/Casks/hako.rb"
echo "##### nobody chose anything ($(date +%T))"
brew install --cask probe/local/hako 2>&1 | tail -1
defaults read me.koki.hako
brew uninstall --cask --zap probe/local/hako
echo "zap ended with $?"
brew untap --force probe/local >/dev/null 2>&1
echo "##### check-cask.sh ($(date +%T))"
.github/scripts/check-cask.sh /tmp/Hako.dmg 2>&1 | grep -E '^(ok|FAILED)|did not quit|Signalling|Running|offense|print_stderr|Domain'
echo "exit ${PIPESTATUS[0]} ($(date +%T))"
exit 0

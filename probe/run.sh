#!/usr/bin/env bash
# A probe, not for merge: check-cask.sh with the cask as it was, which is to fail,
# and with the new one.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
id=me.koki.hako
curl -fsSL -o /tmp/Hako.dmg https://github.com/koki-develop/hako/releases/download/v0.8.0/Hako_0.8.0_aarch64.dmg
for which in old new; do
  echo "=== $which"
  SECONDS=0
  "$which/check-cask.sh" /tmp/Hako.dmg 2>&1 | grep -E '^(ok|FAILED)|did not quit|Signalling|signal|uninstall quit'
  echo "exit ${PIPESTATUS[0]} after $SECONDS s"
  pkill -9 -f '^/Applications/Hako.app/Contents/MacOS/'
  defaults delete "$id" 2>/dev/null
  rm -rf "$HOME/Library/Application Support/$id" "$HOME/Library/Logs/$id"
done
exit 0

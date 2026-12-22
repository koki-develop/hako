#!/usr/bin/env bash
# A probe, not for merge (DEV-406): what macOS holds of the login items.
#   state.sh [plist]
cd "$(dirname "$0")" || exit 1
plist="${1:-$HOME/Library/LaunchAgents/Hako.plist}"
P="${P:-/Applications/Kakunin.app}"
"$P/Contents/MacOS/kakunin" legacy "$plist"
"$P/Contents/MacOS/kakunin" status
echo "--- System Events: $(osascript -e 'tell application "System Events" to get {name, path} of every login item' 2>&1)"
echo "--- launchctl: $(launchctl print-disabled "gui/$(id -u)" | grep -i 'hako\|kakunin' | tr -s '\t\n ' ' ')"
echo "--- background task management:"
sudo sfltool dumpbtm 2>&1 | python3 -c '
import re, sys
for item in re.split(r"\n\s*#\d+:", sys.stdin.read()):
    if re.search("hako|kakunin|koki", item, re.I):
        keep = [l.strip() for l in item.splitlines() if re.search("Name|Type|Disposition|Identifier|URL|Executable|Parent", l)]
        print(" | ".join(keep))
'

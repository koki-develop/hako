#!/usr/bin/env bash
# A probe, not for merge (DEV-406). It is for a runner of CI alone.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
probe="$PWD"
[[ "${CI:-}" == true ]] || exit 1
section() { printf '\n########## %s\n' "$1"; }
if [[ -d /Applications/Xcode_26.6.app ]]; then export DEVELOPER_DIR=/Applications/Xcode_26.6.app/Contents/Developer; fi
sw_vers
mkdir -p shots
swiftc -O app.swift -o app-bin 2>&1 | grep error: && exit 1
swiftc -O ui.swift -o ui 2>&1 | grep error: && exit 1
chmod +x state.sh

# An app of its own for the new way, whose versions differ as those of an update.
make_app() { # <where> <version>
  rm -rf "$1"
  mkdir -p "$1/Contents/MacOS"
  cp app-bin "$1/Contents/MacOS/kakunin"
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>me.koki.kakunin</string><key>CFBundleExecutable</key><string>kakunin</string><key>CFBundleName</key><string>Kakunin</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>$2</string><key>CFBundleVersion</key><string>$2</string><key>LSUIElement</key><true/></dict></plist>
P
  codesign -s - -f "$1"
}
app=/Applications/Kakunin.app
k() { "$app/Contents/MacOS/kakunin" "$@"; }
make_app "$app" 1.0

section "1. Hako v0.3.0 as it is, switched off in System Settings"
curl -fsSL -o hako.dmg https://github.com/koki-develop/hako/releases/download/v0.3.0/Hako_0.3.0_aarch64.dmg
mkdir mnt && diskutil image attach --readOnly --nobrowse --mountPoint "$PWD/mnt" hako.dmg >/dev/null
rm -rf /Applications/Hako.app
cp -R mnt/Hako.app /Applications/ && diskutil eject "$PWD/mnt" >/dev/null
xattr -dr com.apple.quarantine /Applications/Hako.app
cp Probe.swift ../checks/Tests/HakoChecks/Probe.swift
export HAKO_APP=/Applications/Hako.app PROBE="$probe"
swift build --package-path ../checks --build-tests 2>&1 | tail -3
swift test --package-path ../checks --skip-build --no-parallel --attachments-path "$probe/shots" --filter Probe 2>&1 | tail -n 700

section "2. Hako moved after it was switched on"
mkdir -p ~/Library/LaunchAgents ~/Applications
hako_plist=~/Library/LaunchAgents/Hako.plist
write_plist() {
  cat >"$hako_plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>Label</key><string>Hako</string><key>AssociatedBundleIdentifiers</key><array></array><key>ProgramArguments</key><array><string>/Applications/Hako.app/Contents/MacOS/hako</string><string>--login</string></array><key>RunAtLoad</key><true/></dict></plist>
P
}
write_plist; sleep 3
if [[ "$(k legacy "$hako_plist")" != *"plist: enabled"* ]]; then
  echo "macOS still holds it back: switching it on in System Settings"
  ./ui open
  for name in Hako "Koki Sato" hako; do ./ui toggle "$name" && break; done
  sleep 2
fi
./state.sh
mv /Applications/Hako.app ~/Applications/Hako.app; sleep 2
echo "moved"; ./state.sh
launchctl bootstrap "gui/$(id -u)" "$hako_plist"; echo "bootstrap: $?"; sleep 2
echo "Hako runs: $(pgrep -fl Hako.app || echo no)"
launchctl print "gui/$(id -u)/Hako" 2>&1 | grep -i 'state\|exit\|program'
launchctl bootout "gui/$(id -u)/Hako"
mv ~/Applications/Hako.app /Applications/Hako.app

section "3. launchctl disable, instead of System Settings"
launchctl disable "gui/$(id -u)/Hako"; sleep 1; ./state.sh
launchctl enable "gui/$(id -u)/Hako"; sleep 1

section "4. The new way: register, unregister, register again"
k status; k register; sleep 2; ./state.sh
k register; k unregister; k unregister; sleep 1; k status; k register; sleep 1; k status
./ui open; ./ui dump; screencapture -x shots/new-on.png

section "5. The new way: removed from Open at Login in System Settings"
./ui remove Kakunin; sleep 2; screencapture -x shots/new-removed.png; ./state.sh
k register; sleep 2; ./state.sh

section "6. The new way: its switch in the background list, if it has one"
./ui quit; ./ui open; ./ui dump | grep -n -i 'kakunin\|hako\|koki'
if ./ui toggle Kakunin; then
  sleep 2; screencapture -x shots/new-off.png; ./state.sh
  k register; k status; k unregister; k status; k register; k status
  ./ui toggle Kakunin; sleep 2; k status
fi
k register; k status

section "7. An update of the app"
make_app "$probe/new/Kakunin.app" 2.0
python3 - "$probe/new/Kakunin.app" "$app" <<'PY'
import ctypes, sys
libc = ctypes.CDLL(None, use_errno=True)
print("swap as Hako updates itself:", libc.renamex_np(sys.argv[1].encode(), sys.argv[2].encode(), 2))
PY
rm -rf "$probe/new"; sleep 3; k status; ./state.sh | tail -n 25
echo "--- as brew upgrade does it: the folder stays, what is in it goes"
make_app "$probe/new/Kakunin.app" 3.0
rm -rf "$app/Contents"; sleep 5; mv "$probe/new/Kakunin.app/Contents" "$app/"; sleep 3; k status
echo "--- the app deleted, and put back a while later"
make_app "$probe/new/Kakunin.app" 4.0
rm -rf "$app"; sleep 10; mv "$probe/new/Kakunin.app" "$app"; sleep 3; k status
echo "--- after what keeps the list has started anew"
sudo killall backgroundtaskmanagementd; sleep 3; k status; ./state.sh | tail -n 25
k register; k status

section "8. The new way: the app moved"
mv "$app" ~/Applications/Kakunin.app; sleep 3
~/Applications/Kakunin.app/Contents/MacOS/kakunin status
P=~/Applications/Kakunin.app ./state.sh | tail -n 30
~/Applications/Kakunin.app/Contents/MacOS/kakunin register
mv ~/Applications/Kakunin.app "$app"; sleep 2; k status; k register; k status

section "9. From the old way to the new: on, then off in System Settings"
k unregister
old=~/Library/LaunchAgents/Kakunin.plist
sed -e 's/Hako/Kakunin/g; s#MacOS/hako#MacOS/kakunin#' "$hako_plist" >"$old"; sleep 3
echo "--- on"; ./state.sh "$old"
rm "$old"; k legacy "$old"; k register; sleep 2; ./state.sh "$old"; k unregister
echo "--- off"
cp "$hako_plist" "$old"; sed -i '' -e 's/Hako/Kakunin/g; s#MacOS/hako#MacOS/kakunin#' "$old"; sleep 3
./ui quit; ./ui open; ./ui dump | grep -n -i 'kakunin'
./ui toggle kakunin || ./ui toggle Kakunin
sleep 2; ./state.sh "$old"
rm "$old"; sleep 2; k legacy "$old"; k status; k register; k status; sleep 2; ./state.sh "$old"

section "10. How the app can tell a start at login"
rm -f /tmp/probe-started.txt
open "$app"; sleep 4
k open-as-login "$app"; sleep 4
open "$app" --args --login; sleep 4
cat /tmp/probe-started.txt
echo "--- Hako is told nothing of it today:"
grep -h 'at login' ~/Library/Logs/me.koki.hako/hako.log | tail -5

section "headers"
sdk="$(xcrun --show-sdk-path)"
sed -n '/typedef NS_ENUM/,/API_AVAIL/p;/@method register/,/registerAndReturn/p;/statusForLegacy/,/;/p' "$sdk/System/Library/Frameworks/ServiceManagement.framework/Headers/SMAppService.h"
./ui quit
exit 0

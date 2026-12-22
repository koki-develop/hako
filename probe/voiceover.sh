#!/usr/bin/env bash
# PROBE, not for merge: has VoiceOver answer AppleScript on a runner of CI.
set -uo pipefail
[[ "${CI:-}" == true ]] || exit 1
sw_vers
csrutil status
ask() {
  perl -e 'alarm shift; exec @ARGV' 10 osascript -e 'tell application "VoiceOver" to return content of last phrase' 2>&1
  echo "(ask: $?)"
}
plists="$HOME/Library/Group Containers/group.com.apple.VoiceOver/Library/Preferences"
defaults write com.apple.VoiceOver4/default SCREnableAppleScript -bool true
defaults write com.apple.VoiceOverTraining doNotShowSplashScreen -bool true
sudo bash -c 'printf a >/private/var/db/Accessibility/.VoiceOverAppleScriptEnabled'
ls -la /private/var/db/Accessibility/ "$plists"
sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "select client, auth_value, indirect_object_identifier from access where service = 'kTCCServiceAppleEvents'"
start() {
  osascript -l JavaScript -e 'ObjC.bindFunction("dlopen", ["void *", ["char *", "int"]]); $.dlopen("/usr/lib/libScreenReader.dylib", 1); ObjC.bindFunction("_ScreenReaderStart", ["void", ["int"]]); $._ScreenReaderStart(0);'
}
time start
for _ in $(seq 20); do pgrep -x VoiceOver && break; sleep 1; done
sleep 8
defaults write com.apple.VoiceOver4/default SCREnableAppleScript -bool true
echo "--- as the runner is"
ask
ask
echo "--- with the runner allowed to ask VoiceOver"
for client in /bin/bash /usr/bin/osascript /opt/hca/hosted-compute-agent /usr/local/opt/runner/provisioner/provisioner; do
  sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier) values ('kTCCServiceAppleEvents', '$client', 1, 2, 3, 1, 0, 'com.apple.VoiceOver')"
done
ask
ask
ls -la "$plists"
exit 0

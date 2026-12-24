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
for client in /bin/bash /usr/bin/osascript /opt/hca/hosted-compute-agent /usr/local/opt/runner/provisioner/provisioner; do
  sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier) values ('kTCCServiceAppleEvents', '$client', 1, 2, 3, 1, 0, 'com.apple.VoiceOver')"
done
defaults write com.apple.VoiceOver AppleLanguages -array ja-JP
defaults write com.apple.VoiceOver4/default AppleLanguages -array ja-JP
start() {
  osascript -l JavaScript -e 'ObjC.bindFunction("dlopen", ["void *", ["char *", "int"]]); $.dlopen("/usr/lib/libScreenReader.dylib", 1); ObjC.bindFunction("_ScreenReaderStart", ["void", ["int"]]); $._ScreenReaderStart(0);'
}
time start
for _ in $(seq 20); do pgrep -x VoiceOver && break; sleep 1; done
sleep 8
defaults write com.apple.VoiceOver4/default SCREnableAppleScript -bool true
for _ in 1 2 3 4 5; do time ask; done
osascript -e 'tell application "System Events" to get name of every window of every process whose visible is true' 2>&1 | head -c 600
exit 0

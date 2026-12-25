#!/usr/bin/env bash
# A probe, not for merge: the icon of Hako Bots, as macOS draws it, where it asks
# for a permission and lists it, and whether the one before it stays after an update.
set -uo pipefail
cd "$(dirname "$0")" || exit
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1
sw_vers; xcodebuild -version
w="$(mktemp -d)"; out="$w/out"; mkdir -p "$out"
at_most() { perl -e 'alarm shift; exec @ARGV or die "$ARGV[0]: $!\n"' "$@"; }
part() { echo "--- $* ($(date +%T))"; }
icon=../src-tauri/icons/HakoBots.icon

part "drawn by Icon Composer"
tool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
for look in Default Dark ClearLight ClearDark TintedLight TintedDark; do
  at_most 30 "$tool" "$icon" --export-image --output-file "$out/$look.png" --platform macOS --rendition "$look" --width 256 --height 256 --scale 1 2>&1 | tail -1
done
at_most 30 "$tool" "$icon" --export-image --output-file "$out/Default-32.png" --platform macOS --rendition Default --width 32 --height 32 --scale 1 2>&1 | tail -1

part "made as bots/make.sh does"
mkdir "$w/made"
at_most 90 actool "$icon" --app-icon HakoBots --compile "$w/made" --platform macosx --target-device mac \
  --minimum-deployment-target 13.0 --output-partial-info-plist "$w/icon.plist" --output-format human-readable-text --notices --warnings
ls -l "$w/made"; cat "$w/icon.plist"
assetutil --info "$w/made/Assets.car" | jq -c '.[] | [.AssetType, .Name, .Appearance, .PixelWidth]'
iconutil -c iconset "$w/made/HakoBots.icns" -o "$w/made.iconset" && ls -l "$w/made.iconset"
cp "$w/made.iconset/icon_128x128@2x.png" "$out/icns-256.png"; cp "$w/made.iconset/icon_16x16.png" "$out/icns-16.png"

# An identity that stays the same between two builds, as the Developer ID does.
cat >"$w/openssl.cnf" <<C
[req]
distinguished_name=dn
x509_extensions=v3
prompt=no
[dn]
CN=Probe
[v3]
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
basicConstraints=critical,CA:false
C
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 2 -keyout "$w/key.pem" -out "$w/cert.pem" -config "$w/openssl.cnf" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$w/key.pem" -in "$w/cert.pem" -out "$w/id.p12" -passout pass:probe
security create-keychain -p probe "$w/probe.keychain-db"
security unlock-keychain -p probe "$w/probe.keychain-db"
security import "$w/id.p12" -k "$w/probe.keychain-db" -P probe -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k probe "$w/probe.keychain-db" >/dev/null
security list-keychains -d user -s "$w/probe.keychain-db" "$HOME/Library/Keychains/login.keychain-db"
id="$(security find-identity -p codesigning "$w/probe.keychain-db" | awk '/"Probe"/ { print $2; exit }')"
echo "identity $id"

cat >"$w/events.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>com.apple.security.automation.apple-events</key><true/></dict></plist>
P

bundle() { # <folder> <identifier> <version> <old or new icon> <more of Info.plist>
  mkdir -p "$1/Contents/MacOS" "$1/Contents/Resources"
  clang -Wall -DBUILD="\"$3\"" -framework ApplicationServices -o "$1/Contents/MacOS/probe" probe.c || exit 1
  local keys="<key>CFBundleIconFile</key><string>icon.icns</string>"
  if [[ "$4" == new ]]; then
    cp "$w/made/"* "$1/Contents/Resources/"
    keys="<key>CFBundleIconFile</key><string>HakoBots</string><key>CFBundleIconName</key><string>HakoBots</string>"
  else cp ../src-tauri/icons/icon.icns "$1/Contents/Resources/icon.icns"; fi
  cat >"$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>$2</string><key>CFBundleExecutable</key><string>probe</string>$keys<key>CFBundlePackageType</key><string>APPL</string><key>CFBundleName</key><string>$(basename "$1" .app)</string><key>CFBundleShortVersionString</key><string>$3</string><key>CFBundleVersion</key><string>$3</string><key>LSUIElement</key><true/>$5</dict></plist>
P
}
words="<key>NSDocumentsFolderUsageDescription</key><string>Bot の作業に使います。</string><key>NSAppleEventsUsageDescription</key><string>Bot の作業に使います。</string>"
hako() { # <version> <old or new icon of Hako Bots>
  local bot="$app/Contents/Helpers/Hako Bots.app"
  rm -rf "$app"; mkdir -p "$app/Contents/Helpers"
  bundle "$app" test.hako "$1" old "$words"
  bundle "$bot" test.hako.bots "$1" "$2" "$words"
  for one in "$bot" "$app"; do
    codesign -f -s "$id" --keychain "$w/probe.keychain-db" -o runtime --entitlements "$w/events.plist" "$one" 2>&1 | grep -v replacing
  done
}
clang -Wall -framework ApplicationServices -o "$w/command" probe.c; codesign -f -s - -i test.command "$w/command"
swiftc -O look.swift -o "$w/look" 2>&1 | grep error:
shot() {
  screencapture -x "$w/$1.png"
  sips -Z 1100 -s format jpeg -s formatOptions 60 "$w/$1.png" --out "$w/$1.jpg" >/dev/null
  echo "SHOT $(sw_vers -productVersion)-$1 $(base64 -i "$w/$1.jpg" | tr -d '\n')"
}
asked() { # What the dialog on the screen says, or nothing
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter" to get value of static texts of window 1' 2>/dev/null
}
allow() {
  osascript -e 'tell application "System Events" to tell process "UserNotificationCenter"
    repeat with b in buttons of window 1
      if name of b is in {"Allow", "OK"} then
        click b
        return "clicked " & name of b
      end if
    end repeat
    return name of buttons of window 1
  end tell' 2>&1
}
windows() { # Every window there is, to see who shows the question
  osascript -e 'tell application "System Events"
    set found to ""
    repeat with p in (every process whose name is not "Finder")
      try
        repeat with w in windows of p
          set found to found & name of p & ": " & (value of static texts of w as text) & " | "
        end repeat
      end try
    end repeat
    return found
  end tell' 2>&1 | cut -c1-600
}
documents=("$w/command" tcc kTCCServiceSystemPolicyDocumentsFolder)
n=0
# Answers the question of a command that runs, if one comes.
answer() { # <pid> <what>
  local run="$1" text=""; n=$((n + 1))
  for _ in $(seq 12); do text="$(asked)"; [[ -n "$text" ]] && break; kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  if [[ -n "$text" ]]; then shot "$n"; echo "$n $2: ASKED [$(cut -c1-90 <<<"$text")] $(allow | cut -c1-60)"
  elif kill -0 "$run" 2>/dev/null; then shot "$n"; echo "$n $2: waits, windows: $(windows)"
  else echo "$n $2: not asked"; fi
  for _ in $(seq 16); do kill -0 "$run" 2>/dev/null || break; sleep 0.5; done
  kill "$run" 2>/dev/null; pkill -x UserNotificationCenter
  echo "$n $2: says $(tr '\n' ' ' <"$w/said")"
}

finder=(/usr/bin/osascript -e 'tell application "Finder" to get name of startup disk')
app=/Applications/Hako.app; P="$app/Contents/MacOS/probe"
inside="$app/Contents/Helpers/Hako Bots.app/Contents/MacOS/probe"
data="$HOME/Library/Application Support/me.koki.hako/hako-bots"; bot="$data/Hako Bots.app"
# As src-tauri/src/bots/hako_bots.rs puts it there.
copy() { mkdir -p "$data"; rm -rf "$data/new"; cp -R "$app/Contents/Helpers/Hako Bots.app" "$data/new"; rm -rf "$bot"; mv "$data/new" "$bot"; }
list() { # <name> <pane>
  pkill -x "System Settings"; sleep 1
  open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?$2"
  for _ in $(seq 12); do
    sleep 1
    texts="$(at_most 5 osascript -e 'tell application "System Events" to tell process "System Settings" to get value of static texts of entire contents of window 1' 2>/dev/null)"
    [[ "$texts" == *"Hako Bots"* ]] && break
  done
  sleep 2; shot "$1"; pkill -x "System Settings"
}
ask() { # <what> <command…>
  local what="$1"; shift
  "$w/command" disclaim "$P" plain "$inside" become "$bot/Contents/MacOS/probe" plain "$@" >"$w/said" 2>&1 & answer "$!" "$what"
}
own() { "$w/command" disclaim "$P" plain "$@" >"$w/said" 2>&1 & answer "$!" "Hako itself"; }

part "before: Hako Bots has the icon of Hako"
hako 1 old; open -g "$app" --args report; sleep 1; copy
"$w/look" "$bot" "$out/ws-before"
own "${documents[@]}"
ask "documents, before" "${documents[@]}"
list before Privacy_FilesAndFolders
part "after an update"
hako 2 new; copy
"$w/look" "$bot" "$out/ws-after"
ask "finder, after" "${finder[@]}"
list after Privacy_FilesAndFolders
list after-automation Privacy_Automation
"$w/look" "$bot" "$out/ws-later"
part "touched"
touch "$bot"; list touched Privacy_FilesAndFolders
part "registered"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$bot"
list registered Privacy_FilesAndFolders
part "end"
for f in "$out"/*.png; do echo "PNG $(sw_vers -productVersion)-$(basename "$f" .png) $(base64 -i "$f" | tr -d '\n')"; done
exit 0

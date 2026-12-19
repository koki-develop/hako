#!/bin/bash
# A probe, not for merge: the same, in a process with a run loop like Hako.
set -u
P=out/icon
W=$(mktemp -d)
CT=/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources
A=$CT/AlertStopIcon.icns
T=/System/Applications/TextEdit.app
mkfifo "$W/in" "$W/out"
$P app < "$W/in" > "$W/out" &
exec 3>"$W/in"; exec 4<"$W/out"
ask() { echo "$*" >&3; read -r h <&4; echo "$h"; }
mt() { stat -f %Fm "$1"; }

echo "== Q1: what makes the app read the picture again"
APP=$W/Probe.app
mkdir -p "$APP/Contents/MacOS"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.hako-probe3</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
</dict></plist>
P
printf '#!/bin/sh\n' > "$APP/Contents/MacOS/run"; chmod +x "$APP/Contents/MacOS/run"
echo "1 only Info.plist: $(ask render "$APP")"
sleep 1.1; mkdir -p "$APP/Contents/Resources"; cp "$A" "$APP/Contents/Resources/AppIcon.icns"; sleep 2
echo "2 icns added: $(ask render "$APP")"
sleep 1.1; touch "$APP/Contents/Info.plist"; sleep 2
echo "3 Info.plist touched: $(ask render "$APP")"
sleep 1.1; touch "$APP"; sleep 2
echo "4 .app touched: $(ask render "$APP")"

echo "== Q2: the icon style"
echo "start: $(ask defaults) $(ask render $T) app=$(ask render-app $T)"
for v in RegularDark ClearLight TintedAutomatic; do
  defaults write -g AppleIconAppearanceTheme "$v"; sleep 3
  echo "theme=$v: $(ask defaults) $(ask render $T) app=$(ask render-app $T) new=$($P render $T)"
done
defaults write -g AppleInterfaceStyle Dark; sleep 3
echo "TintedAutomatic+Dark: $(ask defaults) $(ask render $T) app=$(ask render-app $T) new-dark=$($P render-in dark $T)"
defaults delete -g AppleInterfaceStyle; defaults delete -g AppleIconAppearanceTheme; sleep 3
echo "deleted: $(ask defaults) $(ask render $T) app=$(ask render-app $T)"
echo "== Q3: the style changed the way System Settings would, with a notification"
defaults write -g AppleIconAppearanceTheme RegularDark
osascript -l JavaScript -e 'ObjC.import("Foundation"); $.NSDistributedNotificationCenter.defaultCenter.postNotificationNameObjectUserInfoDeliverImmediately("AppleInterfaceThemeChangedNotification", $(), $(), true)' >/dev/null 2>&1
sleep 3
echo "RegularDark+notification: $(ask render $T) app=$(ask render-app $T)"
defaults delete -g AppleIconAppearanceTheme
exec 3>&-
echo done

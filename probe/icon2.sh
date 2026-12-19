#!/bin/bash
# A probe, not for merge.
set -u
P=out/icon
W=$(mktemp -d)
CT=/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources
A=$CT/AlertStopIcon.icns
T=/System/Applications/TextEdit.app
mkfifo "$W/in" "$W/out"
$P serve < "$W/in" > "$W/out" &
exec 3>"$W/in"; exec 4<"$W/out"
ask() { echo "$*" >&3; read -r h <&4; echo "$h"; }
mt() { stat -f %Fm "$1"; }

echo "== P1: what makes macOS read the picture of an app again"
APP=$W/Probe.app
mkdir -p "$APP/Contents/MacOS"
cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.hako-probe2</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
</dict></plist>
P
printf '#!/bin/sh\n' > "$APP/Contents/MacOS/run"; chmod +x "$APP/Contents/MacOS/run"
GENERIC=$(ask render "$APP"); echo "1 only Info.plist: long=$GENERIC new=$($P render "$APP")"
APPM=$(mt "$APP")
sleep 1.1; mkdir -p "$APP/Contents/Resources"; cp "$A" "$APP/Contents/Resources/AppIcon.icns"
echo "2 icns added, .app mtime same ($APPM -> $(mt "$APP")): long=$(ask render "$APP") new=$($P render "$APP")"
sleep 1.1; touch "$APP/Contents/Info.plist"
echo "3 Info.plist touched: long=$(ask render "$APP") new=$($P render "$APP")"
sleep 1.1; touch -t 202001010000 "$APP"
echo "4 .app mtime set back to 2020 ($(mt "$APP")): long=$(ask render "$APP") new=$($P render "$APP") generic=$GENERIC"
B=$CT/AlertNoteIcon.icns
sleep 1.1; cat "$B" > "$APP/Contents/Resources/AppIcon.icns"; touch -t 202101010000 "$APP"
echo "5 icns rewritten and .app mtime moved: long=$(ask render "$APP") new=$($P render "$APP")"
sleep 1.1; touch -t 202001010000 "$APP"
echo "6 .app mtime back to an earlier value already seen: long=$(ask render "$APP")"

echo "== P2: the icon style, in a process that keeps running"
echo "start: $(ask defaults) long=$(ask render $T) new=$($P render $T)"
for v in RegularDark ClearLight TintedAutomatic; do
  defaults write -g AppleIconAppearanceTheme "$v"; sleep 1
  echo "theme=$v: $(ask defaults) long=$(ask render $T) long-dark=$(ask render-in dark $T) new=$($P render $T)"
done
defaults write -g AppleInterfaceStyle Dark; sleep 1
echo "TintedAutomatic+Dark: $(ask defaults) long=$(ask render $T) long-dark=$(ask render-in dark $T) new=$($P render $T) new-dark=$($P render-in dark $T)"
defaults write -g AppleIconAppearanceTheme RegularAutomatic; sleep 1
echo "RegularAutomatic+Dark: $(ask defaults) long=$(ask render $T) long-light=$(ask render-in light $T) long-dark=$(ask render-in dark $T)"
defaults delete -g AppleInterfaceStyle; sleep 1
echo "RegularAutomatic+Light: $(ask defaults) long=$(ask render $T) long-dark=$(ask render-in dark $T)"
defaults delete -g AppleIconAppearanceTheme; sleep 1
echo "deleted: $(ask defaults) long=$(ask render $T) new=$($P render $T)"
exec 3>&-
echo done

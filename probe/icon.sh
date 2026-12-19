#!/bin/bash
# A probe, not for merge.
set -u
P=out/icon
W=$(mktemp -d)
APP=$W/Probe.app
sw_vers
CT=/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources
ls "$CT" | grep -c icns
A=$CT/AlertStopIcon.icns
B=$CT/AlertNoteIcon.icns
ls -la "$A" "$B"

stamp() { # mtimes in ns of the places an icon may come from
  local app=$1
  for p in "" /Contents /Contents/Info.plist /Contents/Resources /Contents/Resources/AppIcon.icns $'/Icon\r'; do
    printf '%s=%s ' "${p:-.app}" "$(stat -f %Fm "$app$p" 2>/dev/null || echo -)"
  done
  echo
}
mkplist() {
cat > "$1/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>run</string>
<key>CFBundleIdentifier</key><string>com.example.hako-probe-$2</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleIconFile</key><string>AppIcon</string>
</dict></plist>
P
}

echo "== A: app with Info.plist, no Resources"
mkdir -p "$APP/Contents/MacOS"; mkplist "$APP" a
printf '#!/bin/sh\n' > "$APP/Contents/MacOS/run"; chmod +x "$APP/Contents/MacOS/run"
sleep 1.1
# one process that lives across every change
coproc SAME { $P same "$APP" x y; }
r() { echo render >&"${SAME[1]}"; read -r h <&"${SAME[0]}"; echo "same-process=$h new-process=$($P render "$APP")"; }
n() { echo note >&"${SAME[1]}"; read -r h <&"${SAME[0]}"; echo "after note: same-process=$(echo render >&"${SAME[1]}"; read -r x <&"${SAME[0]}"; echo $x)"; }
stamp "$APP"; r
GENERIC=$($P render "$APP")

echo "== B: add Resources/AppIcon.icns (A), nothing else touched"
sleep 1.1; mkdir -p "$APP/Contents/Resources"; cp "$A" "$APP/Contents/Resources/AppIcon.icns"
stamp "$APP"; r; n

echo "== C: overwrite AppIcon.icns in place with B"
sleep 1.1; cat "$B" > "$APP/Contents/Resources/AppIcon.icns"
stamp "$APP"; r; n

echo "== C2: replace AppIcon.icns by rename (atomic) with A"
sleep 1.1; cp "$A" "$APP/Contents/Resources/.tmp"; mv "$APP/Contents/Resources/.tmp" "$APP/Contents/Resources/AppIcon.icns"
stamp "$APP"; r; n

echo "== D: custom icon via NSWorkspace.setIcon (B)"
sleep 1.1; $P seticon "$APP" "$B"
stamp "$APP"; ls -la@ "$APP" | head; xattr -l "$APP" | head -5 | cut -c1-120; r; n

echo "== E: remove the custom icon"
sleep 1.1; $P seticon "$APP" -
stamp "$APP"; ls -la@ "$APP" | head; r; n

echo "== F: copy in progress (ditto keeps times), Info.plist first"
SRC=$APP; DST=$W/Dest/Probe.app
mkdir -p "$DST/Contents/MacOS"; cp -p "$SRC/Contents/Info.plist" "$DST/Contents/"; cp -p "$SRC/Contents/MacOS/run" "$DST/Contents/MacOS/"
echo "mid:"; stamp "$DST"; echo "mid render=$($P render "$DST") generic=$GENERIC"
sleep 1.1
rm -rf "$DST"; ditto "$SRC" "$DST"
echo "after ditto:"; stamp "$DST"; echo "src:"; stamp "$SRC"; echo "render dst=$($P render "$DST") src=$($P render "$SRC")"

echo "== F2: Finder duplicate"
FD=$W/Finder; mkdir -p "$FD"
osascript -e "tell application \"Finder\" to duplicate (POSIX file \"$SRC\" as alias) to (POSIX file \"$FD\" as alias)" 2>&1 | head -3
stamp "$FD/Probe.app"

echo "== G: appearance"
T=/System/Applications/TextEdit.app
echo "default=$($P render $T) aqua=$($P render-in light $T) dark=$($P render-in dark $T)"
defaults read -g 2>/dev/null | grep -i -E 'icon|appearance|tint' | head
for v in RegularDark TintedAutomatic ClearAutomatic; do
  defaults write -g AppleIconAppearanceTheme "$v"
  echo "theme=$v default=$($P render $T) aqua=$($P render-in light $T) dark=$($P render-in dark $T)"
done
defaults delete -g AppleIconAppearanceTheme
echo "theme=deleted default=$($P render $T)"
defaults write -g AppleInterfaceStyle Dark
echo "interface=Dark default=$($P render $T) generic-app=$($P render "$W/Dest/Probe.app")"
defaults delete -g AppleInterfaceStyle
exec {SAME[1]}>&-
echo done

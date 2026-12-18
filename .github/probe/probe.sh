#!/usr/bin/env bash
# Temporary probe for DEV-345 planning.
set -uo pipefail
work="$(mktemp -d)"
swiftc -O .github/probe/names.swift -o "$work/names"

echo "== sw_vers"; sw_vers
echo "== defaults AppleLanguages"; defaults read -g AppleLanguages || true

echo "== apps: /Applications, /System/Applications, ~/Applications (depth 1 and 2)"
for root in /Applications /System/Applications "$HOME/Applications"; do
  echo "-- $root"
  ls -la "$root" 2>&1 | head -80
  find "$root" -maxdepth 3 -name '*.app' -prune 2>/dev/null | sort | head -200
done
echo "== nested .app deeper than 2 under /Applications (count)"
find /Applications -mindepth 3 -name '*.app' -prune 2>/dev/null | head -20
echo "== /System/Library/CoreServices/Applications"; ls -la /System/Library/CoreServices/Applications
echo "== /System/Library/CoreServices/*.app"; ls -d /System/Library/CoreServices/*.app

echo "== resources of system apps"
for app in /System/Applications/Notes.app "/System/Applications/System Settings.app" /System/Applications/Utilities/Terminal.app /System/Library/CoreServices/Finder.app "/System/Library/CoreServices/Applications/Archive Utility.app"; do
  echo "-- $app"
  ls "$app/Contents/Resources" | grep -iE 'loctable|InfoPlist|^ja|^en|Base' | head -20
  plutil -p "$app/Contents/Info.plist" | grep -E 'CFBundleName|CFBundleDisplayName|LSHasLocalizedDisplayName|CFBundleDevelopmentRegion' || true
  if [[ -f "$app/Contents/Resources/InfoPlist.loctable" ]]; then
    echo "   loctable ja:"; plutil -extract ja xml1 -o - "$app/Contents/Resources/InfoPlist.loctable" 2>&1 | head -20
  fi
  if [[ -f "$app/Contents/Resources/ja.lproj/InfoPlist.strings" ]]; then
    echo "   ja.lproj/InfoPlist.strings:"; plutil -p "$app/Contents/Resources/ja.lproj/InfoPlist.strings" 2>&1 | head
  fi
done

# macOS ships bash 3.2, which has no mapfile.
sample=()
while IFS= read -r line; do sample+=("$line"); done < <( (find /System/Applications -maxdepth 2 -name '*.app' -prune; ls -d /System/Library/CoreServices/Applications/*.app /System/Library/CoreServices/Finder.app; find /Applications -maxdepth 2 -name '*.app' -prune) | sort)

echo "== names, CLI, default languages"
"$work/names" "${sample[@]}"
echo "== names, CLI, -AppleLanguages (ja)"
"$work/names" "${sample[@]}" -AppleLanguages '(ja)' 2>&1 | tail -n +1
echo "== names, inside a .app with development region en and no lproj, launched with -AppleLanguages (ja)"
bundle="$work/Probe.app/Contents"
mkdir -p "$bundle/MacOS"
cp "$work/names" "$bundle/MacOS/names"
cat >"$bundle/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>names</string>
<key>CFBundleIdentifier</key><string>me.koki.probe</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
"$bundle/MacOS/names" /System/Applications/Notes.app "/System/Applications/System Settings.app" /System/Applications/Utilities/Terminal.app /System/Library/CoreServices/Finder.app -AppleLanguages '(ja)'
echo "== same, global AppleLanguages ja"
defaults write -g AppleLanguages -array ja en
"$bundle/MacOS/names" /System/Applications/Notes.app "/System/Applications/System Settings.app" /System/Applications/Utilities/Terminal.app /System/Library/CoreServices/Finder.app
"$work/names" /System/Applications/Notes.app /System/Applications/Utilities/Terminal.app
echo "== same, inside a .app that declares CFBundleLocalizations en and ja"
/usr/libexec/PlistBuddy -c "Add :CFBundleLocalizations array" -c "Add :CFBundleLocalizations:0 string en" -c "Add :CFBundleLocalizations:1 string ja" "$bundle/Info.plist"
"$bundle/MacOS/names" /System/Applications/Notes.app "/System/Applications/System Settings.app" /System/Applications/Utilities/Terminal.app /System/Library/CoreServices/Finder.app "/System/Library/CoreServices/Applications/Archive Utility.app" /Applications/Safari.app
echo "== same declared bundle, launched with -AppleLanguages (en)"
"$bundle/MacOS/names" /System/Applications/Notes.app "/System/Applications/System Settings.app" -AppleLanguages '(en)'
echo "== mdls"; mdls -name kMDItemDisplayName -name kMDItemAlternateNames /System/Applications/Notes.app || true

#!/usr/bin/env bash
# A probe, not for merge: what makes macOS ask whether an app may read what
# others copied. Only for a Mac of CI, which is thrown away.
set -uo pipefail
cd "$(dirname "$0")" || exit 1
[[ ${CI:-} == true && ${GITHUB_ACTIONS:-} == true ]] || exit 1

w=$(mktemp -d)
swiftc -O -swift-version 5 main.swift -o "$w/drive" 2>&1 | grep error:
[[ -x $w/drive ]] || exit 1
codesign --force --sign - "$w/drive"

# name, what is on the clipboard, who copied it, how it is read
try() {
  local id="me.koki.hako.probe.$1" a="$w/$1.app" p out
  p="$a/Contents/MacOS/Probe"
  out="$w/$1.txt"
  mkdir -p "$a/Contents/MacOS"
  cp "$w/drive" "$p"
  plutil -create xml1 "$a/Contents/Info.plist"
  for pair in CFBundleIdentifier="$id" CFBundleExecutable=Probe CFBundleName=Probe CFBundlePackageType=APPL; do
    plutil -insert "${pair%%=*}" -string "${pair#*=}" "$a/Contents/Info.plist"
  done
  codesign --force --sign - "$a"
  defaults write "$id" EnablePasteboardPrivacyDeveloperPreview -bool yes
  echo "--- $1: the clipboard holds $2, copied by $3, read as $4"
  if [[ $3 == itself ]]; then "$p" copy "$2"; else "$w/drive" copy "$2"; fi
  open -n --stdout "$out" "$a" --args read "$4"
  sleep 2
  kill -USR1 "$(sed -n 's/.*ready //p' "$out")"
  sleep 3
  screencapture -x -t jpg "$w/s.jpg"
  sips -Z 1000 -s formatOptions 45 "$w/s.jpg" >/dev/null
  cat "$out"
  echo "=== picture $1 $(base64 -i "$w/s.jpg")"
  pkill -x Probe
  sleep 0.5
}
try text word another text
try image-text image another text
try image-any image another any
try own word itself text
exit 0

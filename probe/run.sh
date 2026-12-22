#!/usr/bin/env bash
# Not for merge (DEV-409).
set -euo pipefail
cd "$(dirname "$0")/.."
echo "== idle, without any permission"
app="$RUNNER_TEMP/Idle.app"; mkdir -p "$app/Contents/MacOS"
swiftc -O -o "$app/Contents/MacOS/idle" probe/idle.swift
swiftc -O -o "$RUNNER_TEMP/key" probe/key.swift
plutil -create xml1 "$app/Contents/Info.plist"
plutil -insert CFBundleIdentifier -string dev.probe.idle "$app/Contents/Info.plist"
plutil -insert CFBundleExecutable -string idle "$app/Contents/Info.plist"
plutil -insert LSUIElement -bool true "$app/Contents/Info.plist"
codesign -s - --force "$app"
log="$RUNNER_TEMP/idle.txt"; : >"$log"
open -g "$app" --args "$log"
sleep 100
echo "key now" >>"$log"; "$RUNNER_TEMP/key"
sleep 16
echo "displaysleepnow" >>"$log"; pmset displaysleepnow
sleep 21
echo "wake" >>"$log"; caffeinate -u -t 1
sleep 11
cat "$log"; pmset -g custom || true
echo "== the checks"
old_dmg="$(ls old/*.dmg)"; key=old/update.key; archive="$(ls "$PWD"/update/*.app.tar.gz)"
source .github/scripts/swift-checks.sh
mountpoint="$(hdiutil attach -nobrowse -readonly "$old_dmg" | sed -nE 's|.*(/Volumes/.*)$|\1|p')"
endpoint="$(jq -r '.plugins.updater.endpoints[0]' "$checks/old-hako.json")"
mkdir "$workdir/new"; tar -xzf "$archive" -C "$workdir/new"
version="$(plutil -extract CFBundleShortVersionString raw "$workdir/new/Hako.app/Contents/Info.plist")"
UPDATE_PUBLIC_KEY="$(<"$key.pub")" TAURI_SIGNING_PRIVATE_KEY="$(<"$key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  .github/scripts/sign-update.sh "$archive" "$version" "${endpoint%/*}/update.tar.gz" "$workdir/latest.json"
cp -R "$workdir/new/Hako.app" /Applications/
export HAKO_APP=/Applications/Hako.app HAKO_OLD_APP="$mountpoint/Hako.app"
export HAKO_UPDATE_LATEST="$workdir/latest.json" HAKO_UPDATE_ARCHIVE="$archive"
build_checks
swift test --package-path "$checks" -c release --skip-build --no-parallel --filter '/Probe/asleep' || true
swift test --package-path "$checks" -c release --skip-build --no-parallel --filter '/Probe/gap' || true
echo "== started while the screen is locked"
pkill -x hako || true; rm -f ~/Library/Logs/me.koki.hako/hako.log; : >"$log"
cat >"$RUNNER_TEMP/lock.swift" <<'S'
import Darwin
let h = dlopen("/System/Library/PrivateFrameworks/login.framework/Versions/Current/login", RTLD_LAZY)
typealias F = @convention(c) () -> Int32
print(unsafeBitCast(dlsym(h, "SACLockScreenImmediate"), to: F.self)())
S
swiftc -o "$RUNNER_TEMP/lock" "$RUNNER_TEMP/lock.swift"; "$RUNNER_TEMP/lock"
sleep 8; tail -1 "$log"
open -n -g /Applications/Hako.app --args --updated; sleep 12
tail -2 "$log"; cat ~/Library/Logs/me.koki.hako/hako.log; pgrep -lx hako || true

#!/usr/bin/env bash
# A probe, not for merge.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
root="$PWD"
export PROBE_LOOKS="$root/probe/looks.txt"
source .github/scripts/swift-checks.sh
set +e
build_checks || exit 1
ids="$(list_tests)"
restart_finder
probe() { # name, seconds
  echo "--- $1 ($(date +%T))"
  local id
  id="$(grep "$1" <<<"$ids")"
  : >"$workdir/p.txt"
  HAKO_CHECKS_PROGRESS="$workdir/p.txt" perl -e 'alarm shift; exec @ARGV' "$2" \
    swift test --package-path "$checks" -c release --skip-build --no-parallel \
    --filter "$1" >"$workdir/out.txt" 2>&1
  echo "status $? of $id"
  grep -E '^(probe|allowed|FAILED)|could not' "$workdir/p.txt"
  grep -E 'Test run|recorded an issue|error:' "$workdir/out.txt" | head -20
}
mkdir "$workdir/mount"
diskutil image attach --readOnly --nobrowse --mountPoint "$workdir/mount" got/hako-macos-arm64/*.dmg
export HAKO_APP="$workdir/mount/Hako.app"
probe Probe/shots 60
probe Probe/unread 200
probe Probe/taken 200
probe Probe/github 330
probe Probe/desktop 260
probe Probe/turned 420

mountpoint="$(diskutil image attach --readOnly --nobrowse got/hako-old/*.dmg | sed -nE 's|.*(/Volumes/.*)$|\1|p')"
archive="$(ls "$root"/got/hako-update/*.tar.gz)"
key="$root/got/hako-old/update.key"
endpoint="$(jq -r '.plugins.updater.endpoints[0]' "$checks/old-hako.json")"
mkdir "$workdir/new"
tar -xzf "$archive" -C "$workdir/new"
version="$(plutil -extract CFBundleShortVersionString raw "$workdir/new/Hako.app/Contents/Info.plist")"
UPDATE_PUBLIC_KEY="$(<"$key.pub")" TAURI_SIGNING_PRIVATE_KEY="$(<"$key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  .github/scripts/sign-update.sh "$archive" "$version" "${endpoint%/*}/update.tar.gz" "$workdir/latest.json"
export HAKO_APP="/Applications/Hako.app" HAKO_OLD_APP="$mountpoint/Hako.app"
export HAKO_UPDATE_LATEST="$workdir/latest.json" HAKO_UPDATE_ARCHIVE="$archive"
probe Update/frames 60
probe Update/lap 480
echo "--- end ($(date +%T))"
exit 0

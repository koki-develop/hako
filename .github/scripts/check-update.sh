#!/usr/bin/env bash
# Checks on a macOS runner that a Hako in use updates itself, with the Swift
# tests of the suite Update in checks/: they start an old Hako, offer it the
# update from this Mac and press what a person would.
#
# usage: check-update.sh <path to the .dmg of the old Hako> <the private key it takes updates of> <archive of the new Hako>
#
# The public key is beside the private one, as `tauri signer generate` leaves
# it.
set -euo pipefail

old_dmg="$1"
key="$2"
archive="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"
scripts="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=.github/scripts/swift-checks.sh
source "$scripts/swift-checks.sh"
# Where macOS puts it when a person opens it. A folder of $TMPDIR would not do:
# /var is a symbolic link, and the updater refuses to run from behind one.
mountpoint="$(diskutil image attach --readOnly --nobrowse "$old_dmg" | sed -nE 's|.*(/Volumes/.*)$|\1|p')"
trap 'diskutil eject "$mountpoint" >/dev/null 2>&1 || true' EXIT

# Signed as a release is, but with the key of the old Hako.
endpoint="$(jq -r '.plugins.updater.endpoints[0]' "$checks/old-hako.json")"
mkdir "$workdir/new"
tar -xzf "$archive" -C "$workdir/new"
version="$(plutil -extract CFBundleShortVersionString raw "$workdir/new/Hako.app/Contents/Info.plist")"
UPDATE_PUBLIC_KEY="$(<"$key.pub")" TAURI_SIGNING_PRIVATE_KEY="$(<"$key")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" \
  "$scripts/sign-update.sh" "$archive" "$version" "${endpoint%/*}/update.tar.gz" "$workdir/latest.json"

[[ -d "$mountpoint/Hako.app" ]] || fail "there is no Hako in the disk image of the old one (at ${mountpoint:-nowhere})"
# The checks put the old Hako there and start it, and the update replaces it.
export HAKO_APP="/Applications/Hako.app"
export HAKO_OLD_APP="$mountpoint/Hako.app"
export HAKO_UPDATE_LATEST="$workdir/latest.json"
export HAKO_UPDATE_ARCHIVE="$archive"

build_checks
updates=()
while IFS= read -r id; do
  if [[ "$id" == *"/Update/"* ]]; then updates+=("$id"); fi
done < <(list_tests)
(("${#updates[@]}" > 0)) || fail "swift test list lists no tests of the update"
restart_finder
run_tests "${updates[@]}"
echo "ok: an old Hako updates itself to $version"

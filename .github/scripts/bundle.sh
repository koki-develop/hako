#!/usr/bin/env bash
# Bundles the app that `tauri build --no-bundle` built, into the .app and the
# disk image.
#
# On the Macs of CI, hdiutil sometimes cannot make the disk image, as something
# else on the Mac still reads what it just wrote: "Resource busy". It passes in
# seconds, and Tauri does not try again, so this does. Whatever else fails is
# not tried again.
#
# usage: bundle.sh [<arguments of tauri bundle>...]
set -euo pipefail

tries=3
pause="${BUNDLE_PAUSE:-10}"
output="$(mktemp)"
trap 'rm -f "$output"' EXIT

for ((try = 1; ; try++)); do
  if bun run tauri bundle --no-sign "$@" 2>&1 | tee "$output"; then exit 0; fi
  # Not when it could not take away a disk image, which Tauri tries again itself.
  grep -q "hdiutil: create failed - Resource busy" "$output" || exit 1
  if ((try == tries)); then
    echo "hdiutil was busy $tries times" >&2
    exit 1
  fi
  echo "::warning::hdiutil was busy (try $try of $tries), trying again in $pause seconds"
  sleep "$pause"
done

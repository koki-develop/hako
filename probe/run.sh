#!/usr/bin/env bash
# A probe, not for merge (DEV-404): the app icon at 1024 px.
set -uo pipefail
out="$RUNNER_TEMP/out"
mkdir -p "$out"
tool="$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool"
for r in Default Dark; do
  "$tool" probe/icons/g.icon --export-image --output-file "$out/g-$r-1024.png" --platform macOS --rendition "$r" --width 1024 --height 1024 --scale 1
done
echo "TAR $(tar -C "$out" -cz . | base64 | tr -d '\n' | fold -w 30000 | sed 's/^/TARPART /')"

#!/usr/bin/env bash
# PROBE, not for merge: puts a picture of a part of the screen into the log.
set -uo pipefail
[[ "${CI:-}" == true ]] || exit 1
screencapture -x -R "$2" "$TMPDIR/$1.png"
sips -s format jpeg -s formatOptions 70 "$TMPDIR/$1.png" --out "$TMPDIR/$1.jpg" >/dev/null
echo "=== picture $1 $2"
base64 <"$TMPDIR/$1.jpg" | fold -w 400 | sed 's/^/PIC /'
echo "=== picture end"

#!/usr/bin/env bash
# Prints the pictures in a folder to the log, as the log is what can be read from away.
set -euo pipefail
for png in "$1"/*.png; do
  name="$(basename "$png" .png)"
  sips -s format jpeg -s formatOptions 85 "$png" --out "$1/$name.jpg" >/dev/null
  echo "SHOTSTART $name $(stat -f %z "$1/$name.jpg")"
  base64 -i "$1/$name.jpg" | tr -d '\n' | fold -w 4000 | sed 's/^/SHOT /'
  echo
  echo "SHOTEND $name"
done

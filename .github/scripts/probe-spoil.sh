#!/usr/bin/env bash
# PROBE. Changes what the server of the probe gives.
set -euo pipefail
cd "$PROBE_WWW"
case "$1" in
altered) cp update.tar.gz kept && printf 'x' | dd of=update.tar.gz bs=1 seek=100000 conv=notrunc 2>/dev/null ;;
cut) cp update.tar.gz kept && head -c 1000000 kept >update.tar.gz ;;
gone) mv update.tar.gz kept ;;
older) sed -i '' 's/"version": "[^"]*"/"version": "0.0.1"/' latest.json ;;
restore)
  if [[ -f kept ]]; then mv kept update.tar.gz; fi
  cp latest.kept latest.json
  ;;
esac

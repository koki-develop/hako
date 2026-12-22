#!/usr/bin/env bash
# Signs the archive an installed Hako updates itself from, and writes the
# latest.json that offers it. It runs for a release with the key of Hako, and in
# CI with a key made for the run.
#
# usage: sign-update.sh <archive> <version> <url the archive will be at> <path to write latest.json to>
# environment:
#   TAURI_SIGNING_PRIVATE_KEY           the private key
#   TAURI_SIGNING_PRIVATE_KEY_PASSWORD  its password, empty when it has none
#   UPDATE_PUBLIC_KEY                   the public key the Hako in use has
set -euo pipefail

archive="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
version="$2"
url="$3"
latest="$4"
scripts="$(cd "$(dirname "$0")" && pwd)"

if [[ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]]; then
  echo "FAILED: TAURI_SIGNING_PRIVATE_KEY is not set" >&2
  exit 1
fi

# Hako takes only an archive signed for the version that is offered
# (requireSignedVersion), so that an old one cannot be passed off as new.
bun run --cwd "$scripts/../.." tauri signer sign --app-version "$version" "$archive" >/dev/null
jq -n --arg version "$version" --arg url "$url" --rawfile signature "$archive.sig" \
  '{version: $version, platforms: {"darwin-aarch64": {url: $url, signature: $signature}}}' >"$latest"
# No Hako in use would take an update signed with another key than the one it
# has.
"$scripts/verify-update.sh" "$latest" "$archive" "$version"

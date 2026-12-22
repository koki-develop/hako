#!/usr/bin/env bash
# Checks an update the way the Hako in use does before it takes one: that the
# archive is signed with the key of Hako, for the version latest.json says. It
# is checked with minisign, and not with the tool that signs.
#
# usage: UPDATE_PUBLIC_KEY=<key> verify-update.sh <latest.json> <archive> <version>
#
# UPDATE_PUBLIC_KEY is the public key as it stands in tauri.conf.json.
set -euo pipefail

latest="$1"
archive="$2"
version="$3"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

[[ -n "${UPDATE_PUBLIC_KEY:-}" ]] || fail "UPDATE_PUBLIC_KEY is not set"
offered="$(jq -r .version "$latest")"
[[ "$offered" == "$version" ]] || fail "latest.json offers $offered, not $version"

# Tauri keeps both in base64.
base64 --decode <<<"$UPDATE_PUBLIC_KEY" >"$workdir/key.pub"
jq -r '.platforms["darwin-aarch64"].signature' "$latest" | base64 --decode >"$workdir/signature"
# The comment is signed too, and says the version the archive was signed for.
comment="$(minisign -V -Q -p "$workdir/key.pub" -x "$workdir/signature" -m "$archive")" ||
  fail "the archive is not signed with the key of Hako"
grep -Fqx "version:$version" <<<"${comment//$'\t'/$'\n'}" ||
  fail "the archive is not signed for $version: $comment"
echo "ok: the archive is signed with the key of Hako, for $version"

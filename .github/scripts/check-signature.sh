#!/usr/bin/env bash
# Checks how the app in the disk image is signed. macOS remembers a permission
# given to an app by the app's designated requirement (DR), and grants it to a
# later build only if that build satisfies the same DR. Every build of Hako is
# signed with the Developer ID of one team, so they all carry the same DR and
# a permission given to one build carries over to the next.
#
# usage: APPLE_TEAM_ID=<team id> check-signature.sh <path to the .dmg>
set -euo pipefail

dmg="$1"
workdir="$(mktemp -d)"
mountpoint="$workdir/mount"
mkdir "$mountpoint"

cleanup() {
  hdiutil detach "$mountpoint" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# The team is read from outside the build, not from its signature: read from
# the signature, it would only be compared with itself.
team="${APPLE_TEAM_ID:-}"
if [[ -z "$team" ]]; then
  echo "FAILED: APPLE_TEAM_ID is not set, so there is no team to check the signature against" >&2
  exit 1
fi

failures=0
fail() {
  echo "FAILED: $1" >&2
  failures=$((failures + 1))
}

# Signed by an identity Apple issued, from its Developer ID authority, as a
# Developer ID Application, to this team (TN3127 explains each term).
developer_id="anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] and certificate leaf[field.1.2.840.113635.100.6.1.13] and certificate leaf[subject.OU] = \"$team\""
# The DR every build is to have: the one codesign gives an app signed with
# that identity.
expected_dr="identifier \"me.koki.hako\" and $developer_id"

hdiutil attach -nobrowse -readonly -mountpoint "$mountpoint" "$dmg" >/dev/null
app="$mountpoint/Hako.app"

if codesign --verify --deep --strict "$app"; then
  echo "ok: the signature of the app is intact"
else
  fail "the signature of the app is broken"
fi

# A requirement the build satisfies is not enough: macOS keeps the DR of the
# build it gave the permission to, so the DR itself has to stay the same.
# Both are compiled before they are compared, as the text codesign prints
# quotes some values and not others.
requirements="$(codesign --display --requirements - "$app" 2>/dev/null)"
actual_dr="$(sed -n 's/^designated => //p' <<<"$requirements")"
if [[ -n "$actual_dr" ]] &&
  csreq -r "=$actual_dr" -b "$workdir/actual.csreq" &&
  csreq -r "=$expected_dr" -b "$workdir/expected.csreq" &&
  cmp -s "$workdir/actual.csreq" "$workdir/expected.csreq"; then
  echo "ok: the designated requirement is the one every build has"
else
  fail "the designated requirement is not the one every build has
  expected: designated => $expected_dr
  actual:   $requirements"
fi
if codesign --verify -R "=$expected_dr" "$app"; then
  echo "ok: the app is signed with the Developer ID of the team"
else
  fail "the app is not signed with the Developer ID of the team"
fi

# Notarization needs the hardened runtime and a secure timestamp.
details="$(codesign --display --verbose=2 "$app" 2>&1)"
# Who signed it, for whoever reads the log.
grep -E '^(Authority|TeamIdentifier|Timestamp)=' <<<"$details" || true
if grep -Eq '^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*runtime' <<<"$details"; then
  echo "ok: the app runs with the hardened runtime"
else
  fail "the app does not run with the hardened runtime"
fi
if grep -q '^Timestamp=' <<<"$details"; then
  echo "ok: the signature of the app has a secure timestamp"
else
  fail "the signature of the app has no secure timestamp"
fi

hdiutil detach "$mountpoint" >/dev/null

if codesign --verify -R "=$developer_id" "$dmg"; then
  echo "ok: the disk image is signed with the Developer ID of the team"
else
  fail "the disk image is not signed with the Developer ID of the team"
fi

if ((failures > 0)); then
  echo "$failures check(s) failed" >&2
  exit 1
fi

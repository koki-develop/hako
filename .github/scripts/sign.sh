#!/usr/bin/env bash
# Signs the app in the disk image, then the disk image, with the Developer ID
# Application certificate. Only Apple's tools touch the key here: the build,
# and the code of its dependencies, ran in a job of its own without it.
#
# usage: sign.sh <path to the .dmg>
# environment:
#   APPLE_CERTIFICATE           the certificate and its private key, a .p12 in base64
#   APPLE_CERTIFICATE_PASSWORD  the password of the .p12
set -euo pipefail

dmg="$1"

if [[ -z "${APPLE_CERTIFICATE:-}" || -z "${APPLE_CERTIFICATE_PASSWORD:-}" ]]; then
  echo "FAILED: APPLE_CERTIFICATE and APPLE_CERTIFICATE_PASSWORD are not set. Secrets are not passed to a pull request from a fork or from Dependabot." >&2
  exit 1
fi

workdir="$(mktemp -d)"
keychain="$workdir/signing.keychain-db"
readwrite="$workdir/readwrite.dmg"
mountpoint="$workdir/mount"
mkdir "$mountpoint"

# The keychain is made for this run and thrown away with it.
keychain_password="$(openssl rand -hex 32)"
echo "::add-mask::$keychain_password"

searched=()
while IFS= read -r line; do
  line="${line#"${line%%[![:space:]]*}"}"
  line="${line#\"}"
  searched+=("${line%\"}")
done < <(security list-keychains -d user)

cleanup() {
  hdiutil detach "$mountpoint" -force >/dev/null 2>&1 || true
  security list-keychains -d user -s "${searched[@]}" >/dev/null 2>&1 || true
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf "$workdir"
}
trap cleanup EXIT

security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
base64 --decode <<<"$APPLE_CERTIFICATE" >"$workdir/certificate.p12"
security import "$workdir/certificate.p12" -k "$keychain" -f pkcs12 \
  -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign >/dev/null
rm "$workdir/certificate.p12"
# Lets codesign use the key without a dialog nobody is there to answer.
security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
  -k "$keychain_password" "$keychain" >/dev/null
# codesign looks for the certificates between the key and Apple's root in the
# keychains it searches; the Developer ID authority is in the system keychain.
security list-keychains -d user -s "$keychain" "${searched[@]}"

# By its hash, not its name: when the certificate is renewed, the old and the
# new one have the same name. A valid one first; failing that, an expired one,
# so that the run says it has expired.
developer_id() {
  awk '/"Developer ID Application: / { print $2; exit }'
}
identity="$(security find-identity -v -p codesigning "$keychain" | developer_id)"
if [[ -z "$identity" ]]; then
  identity="$(security find-identity -p codesigning "$keychain" | developer_id)"
fi
if [[ -z "$identity" ]]; then
  echo "FAILED: APPLE_CERTIFICATE holds no Developer ID Application certificate with its key" >&2
  exit 1
fi

certificate="$(security find-certificate -a -Z -p "$keychain" |
  awk -v hash="$identity" '
    /^SHA-1 hash: / { mine = ($3 == hash) }
    mine && /^-----BEGIN CERTIFICATE-----$/ { keep = 1 }
    keep { print }
    keep && /^-----END CERTIFICATE-----$/ { exit }')"
if [[ -z "$certificate" ]]; then
  echo "FAILED: the certificate of the identity $identity is not in the keychain" >&2
  exit 1
fi
expires="$(openssl x509 -noout -enddate <<<"$certificate")"
expires="${expires#notAfter=}"
if ! openssl x509 -noout -checkend 0 <<<"$certificate" >/dev/null; then
  echo "FAILED: the Developer ID certificate expired on $expires. Make a new one and replace APPLE_CERTIFICATE and APPLE_CERTIFICATE_PASSWORD." >&2
  exit 1
fi
echo "The Developer ID certificate expires on $expires"
if ! openssl x509 -noout -checkend $((30 * 24 * 60 * 60)) <<<"$certificate" >/dev/null; then
  echo "::warning::The Developer ID certificate expires on $expires. Make a new one and replace APPLE_CERTIFICATE and APPLE_CERTIFICATE_PASSWORD."
fi

# A compressed disk image cannot be written to, so the app is signed in a copy
# that can, which then becomes the disk image again.
hdiutil convert "$dmg" -format UDRW -o "$readwrite" >/dev/null
hdiutil attach "$readwrite" -readwrite -nobrowse -noverify -noautoopen -mountpoint "$mountpoint" >/dev/null
codesign --force --options runtime --timestamp --keychain "$keychain" --sign "$identity" "$mountpoint/Hako.app"
hdiutil detach "$mountpoint" >/dev/null || hdiutil detach "$mountpoint" -force >/dev/null
rm "$dmg"
hdiutil convert "$readwrite" -format UDZO -imagekey zlib-level=9 -o "$dmg" >/dev/null
codesign --force --timestamp --keychain "$keychain" --sign "$identity" "$dmg"
echo "Signed $dmg"

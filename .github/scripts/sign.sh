#!/usr/bin/env bash
# Signs the app in the disk image, then the disk image, with the Developer ID
# Application certificate. For a release it also has Apple notarize the app,
# then the disk image, and staples each ticket to what it is for. Only Apple's
# tools touch the keys here: the build, and the code of its dependencies, ran
# in a job of its own without them.
#
# The app gets the entitlements in src-tauri/signing, which give it a place of
# its own in the keychain, and the profile there, with which Apple allows them.
# macOS does not start an app whose profile has expired or does not name its
# certificate, so the profile is checked first. Nor does it start one whose
# profile does not allow its entitlements, which the checks that start it see.
# Hako Bots, the app inside it, needs no profile for its own.
#
# Beside the disk image it leaves the signed app as an archive, <name of the
# .dmg>.app.tar.gz, which an installed Hako updates itself from.
#
# usage: sign.sh <path to the .dmg>
# environment:
#   APPLE_CERTIFICATE           the certificate and its private key, a .p12 in base64
#   APPLE_CERTIFICATE_PASSWORD  the password of the .p12
#   NOTARIZE                    "true" to notarize; then also:
#   APPLE_API_KEY               a Team API key of App Store Connect, the .p8 as it is
#   APPLE_API_KEY_ID            the ID of that key
#   APPLE_API_ISSUER_ID         the issuer ID of the team's keys
set -euo pipefail

dmg="$1"
notarizing="${NOTARIZE:-}"
signing="$(cd "$(dirname "$0")/../.." && pwd)/src-tauri/signing"
profile="$signing/Hako.provisionprofile"
entitlements="$signing/Hako.entitlements"
bot_entitlements="$signing/HakoBots.entitlements"

if [[ -z "${APPLE_CERTIFICATE:-}" || -z "${APPLE_CERTIFICATE_PASSWORD:-}" ]]; then
  echo "FAILED: APPLE_CERTIFICATE and APPLE_CERTIFICATE_PASSWORD are not set. Secrets are not passed to a pull request from a fork or from Dependabot." >&2
  exit 1
fi
if [[ "$notarizing" == true ]] &&
  [[ -z "${APPLE_API_KEY:-}" || -z "${APPLE_API_KEY_ID:-}" || -z "${APPLE_API_ISSUER_ID:-}" ]]; then
  echo "FAILED: notarizing needs APPLE_API_KEY, APPLE_API_KEY_ID and APPLE_API_ISSUER_ID" >&2
  exit 1
fi

workdir="$(mktemp -d)"
keychain="$workdir/signing.keychain-db"
readwrite="$workdir/readwrite.dmg"
mountpoint="$workdir/mount"
app="$workdir/Hako.app"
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
  diskutil eject force "$mountpoint" >/dev/null 2>&1 || true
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
  echo "FAILED: the Developer ID certificate expired on $expires. Make a new one and replace APPLE_CERTIFICATE, APPLE_CERTIFICATE_PASSWORD and the profile (src-tauri/signing/AGENTS.md)." >&2
  exit 1
fi
echo "The Developer ID certificate expires on $expires"
if ! openssl x509 -noout -checkend $((30 * 24 * 60 * 60)) <<<"$certificate" >/dev/null; then
  echo "::warning::The Developer ID certificate expires on $expires. Make a new one and replace APPLE_CERTIFICATE, APPLE_CERTIFICATE_PASSWORD and the profile (src-tauri/signing/AGENTS.md)."
fi

# What the profile says, which is a property list that Apple signed.
allowed="$workdir/profile.plist"
security cms -D -i "$profile" -o "$allowed"
profile_expires="$(plutil -extract ExpirationDate raw -o - "$allowed")"
# Both are in UTC and written alike, so the earlier one sorts first.
if [[ ! "$profile_expires" > "$(date -u +%Y-%m-%dT%H:%M:%SZ)" ]]; then
  echo "FAILED: the profile expired on $profile_expires. Make a new one and replace $profile." >&2
  exit 1
fi
named=false
for ((i = 0; i < $(plutil -extract DeveloperCertificates raw -o - "$allowed"); i++)); do
  fingerprint="$(plutil -extract "DeveloperCertificates.$i" raw -o - "$allowed" |
    base64 --decode | shasum | awk '{ print toupper($1) }')"
  if [[ "$fingerprint" == "$identity" ]]; then named=true; fi
done
if [[ "$named" != true ]]; then
  echo "FAILED: the profile does not name the certificate of APPLE_CERTIFICATE ($identity). Edit the profile at Apple to have it, and replace $profile." >&2
  exit 1
fi
echo "The profile names the certificate, and expires on $profile_expires"

# Has Apple notarize a ZIP archive or a disk image and waits for the answer.
# The log is printed whatever the answer, as Apple asks: it can hold warnings
# even when the submission is accepted.
notarize() {
  local file="$1"
  local submission="$workdir/submission.json"
  local credentials=(--key "$workdir/api-key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER_ID")
  echo "Notarizing $(basename "$file")"
  # notarytool exits non-zero when the submission is rejected or the wait runs
  # out; the submission and its log are printed all the same.
  xcrun notarytool submit "$file" "${credentials[@]}" --wait --timeout 45m --output-format json >"$submission" || true
  cat "$submission"
  echo
  local id status
  id="$(plutil -extract id raw -o - "$submission" 2>/dev/null || true)"
  status="$(plutil -extract status raw -o - "$submission" 2>/dev/null || true)"
  if [[ -n "$id" ]]; then
    if xcrun notarytool log "$id" "${credentials[@]}" "$workdir/notary-log.json" >/dev/null; then
      cat "$workdir/notary-log.json"
      echo
    else
      echo "The log of submission $id could not be fetched"
    fi
  fi
  if [[ "$status" != Accepted ]]; then
    echo "FAILED: Apple did not notarize $(basename "$file"): ${status:-no answer}" >&2
    exit 1
  fi
}

if [[ "$notarizing" == true ]]; then
  (umask 077 && printf '%s\n' "$APPLE_API_KEY" >"$workdir/api-key.p8")
fi

# A compressed disk image cannot be written to, so the app is signed outside it
# and put in a copy that can, which then becomes the disk image again. Not signed
# in that copy: codesign writes the executable a second time beside the first, and
# the copy has little more room than Tauri left, about 20 MB.
diskutil image create from --format RAW "$dmg" "$readwrite" >/dev/null
diskutil image attach --nobrowse --mountPoint "$mountpoint" "$readwrite" >/dev/null
ditto "$mountpoint/Hako.app" "$app"
cp "$profile" "$app/Contents/embedded.provisionprofile"
# From the inside out, as the signature of the app covers the one of Hako Bots.
codesign --force --options runtime --timestamp --entitlements "$bot_entitlements" \
  --keychain "$keychain" --sign "$identity" "$app/Contents/Helpers/Hako Bots.app"
codesign --force --options runtime --timestamp --entitlements "$entitlements" \
  --keychain "$keychain" --sign "$identity" "$app"
# The app gets a ticket of its own, so that it opens without a network once it
# is out of the disk image. Apple takes an app in a ZIP archive.
if [[ "$notarizing" == true ]]; then
  ditto -c -k --keepParent "$app" "$workdir/Hako.zip"
  notarize "$workdir/Hako.zip"
  xcrun stapler staple "$app"
fi
# After the ticket is on the app, so that the app an update puts in place has
# it. The files macOS would add for what an archive cannot hold are left out:
# they would be put in the app.
COPYFILE_DISABLE=1 tar -czf "${dmg%.dmg}.app.tar.gz" -C "$workdir" Hako.app
# First gone, as both do not fit.
rm -rf "$mountpoint/Hako.app"
ditto "$app" "$mountpoint/Hako.app"
diskutil eject "$mountpoint" >/dev/null || diskutil eject force "$mountpoint" >/dev/null
rm "$dmg"
diskutil image create from --format UDZO "$readwrite" "$dmg" >/dev/null
codesign --force --timestamp --keychain "$keychain" --sign "$identity" "$dmg"
echo "Signed $dmg"
if [[ "$notarizing" == true ]]; then
  notarize "$dmg"
  xcrun stapler staple "$dmg"
  echo "Notarized $dmg"
fi

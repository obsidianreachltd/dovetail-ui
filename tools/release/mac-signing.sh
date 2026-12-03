#!/bin/sh
# Makes the developer's signing identity and notary key ready on a macOS
# runner for the release (M31, D0039), from the repository's secrets:
#
#   MACOS_CERTIFICATE           a Developer ID Application certificate with
#                               its private key: a .p12 file, in base64
#   MACOS_CERTIFICATE_PASSWORD  the .p12 file's password
#   MACOS_NOTARY_KEY            an App Store Connect API key: the .p8 file's
#                               text
#   MACOS_NOTARY_KEY_ID         the key's id
#   MACOS_NOTARY_ISSUER         the key's issuer id
#
# It imports the certificate into a keychain of its own, stores the key
# there as the `notarytool` profile `dovetail`, and writes
# DOVETAIL_SIGN_IDENTITY, DOVETAIL_NOTARY_PROFILE and
# DOVETAIL_NOTARY_KEYCHAIN to $GITHUB_ENV for `tools/release`. Without the
# certificate it does nothing, and the programs are signed ad hoc. Without
# the key they are signed but not notarised.
#
#     tools/release/mac-signing.sh            make it ready
#     tools/release/mac-signing.sh --remove   delete the keychain

set -eu

work="${RUNNER_TEMP:?RUNNER_TEMP is not set}/dovetail-signing"
keychain="$work/dovetail.keychain-db"

if [ "${1:-}" = --remove ]; then
  if [ -f "$keychain" ]; then
    security delete-keychain "$keychain"
  fi
  rm -rf "$work"
  exit 0
fi

if [ -z "${MACOS_CERTIFICATE:-}" ]; then
  echo "::notice::There is no MACOS_CERTIFICATE secret, so the macOS programs are signed ad hoc and not notarised."
  exit 0
fi

rm -rf "$work"
mkdir -p "$work"
chmod 700 "$work"
# The keychain's own password: made here, used only here.
password=$(openssl rand -base64 24)
printf '%s' "$MACOS_CERTIFICATE" | base64 --decode >"$work/certificate.p12"

security create-keychain -p "$password" "$keychain"
# Locks after six hours, not the default five minutes.
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/certificate.p12" -k "$keychain" \
  -P "${MACOS_CERTIFICATE_PASSWORD:-}" -T /usr/bin/codesign
rm -f "$work/certificate.p12"
# Lets codesign use the key without asking.
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" \
  "$keychain" >/dev/null
# Searched as well as the keychains that were searched already.
# shellcheck disable=SC2046 # each keychain is one word
security list-keychains -d user -s "$keychain" \
  $(security list-keychains -d user | tr -d '"')

identity=$(security find-identity -v -p codesigning "$keychain" |
  awk '/Developer ID Application/ { print $2; exit }')
if [ -z "$identity" ]; then
  echo "::error::MACOS_CERTIFICATE holds no Developer ID Application identity."
  exit 1
fi
echo "Signing with $(security find-identity -v -p codesigning "$keychain" |
  sed -n 's/.*"\(Developer ID Application:.*\)"/\1/p' | head -n 1)"
echo "DOVETAIL_SIGN_IDENTITY=$identity" >>"$GITHUB_ENV"

if [ -z "${MACOS_NOTARY_KEY:-}" ]; then
  echo "::notice::There is no MACOS_NOTARY_KEY secret, so the macOS programs are signed but not notarised."
  exit 0
fi
printf '%s\n' "$MACOS_NOTARY_KEY" >"$work/notary.p8"
xcrun notarytool store-credentials dovetail \
  --key "$work/notary.p8" \
  --key-id "${MACOS_NOTARY_KEY_ID:?MACOS_NOTARY_KEY_ID is not set}" \
  --issuer "${MACOS_NOTARY_ISSUER:?MACOS_NOTARY_ISSUER is not set}" \
  --keychain "$keychain"
rm -f "$work/notary.p8"
{
  echo "DOVETAIL_NOTARY_PROFILE=dovetail"
  echo "DOVETAIL_NOTARY_KEYCHAIN=$keychain"
} >>"$GITHUB_ENV"
echo "Notarising with the App Store Connect key $MACOS_NOTARY_KEY_ID"

#!/usr/bin/env bash
# Sign "FI CSV.app" and zip it for download. Used by CI and by hand.
# Usage: scripts/sign-macos.sh "path/to/FI CSV.app" out.zip
#
#   MACOS_SIGN_IDENTITY    "Developer ID Application: Name (TEAMID)", or just
#                          "Developer ID Application" to use the one in the keychain.
#                          Unset: ad-hoc signature, and macOS warns on first open.
#   MACOS_NOTARY_PROFILE   a keychain profile made with `xcrun notarytool store-credentials`.
#                          When set, Apple checks the app and its approval is stapled on.
#   MACOS_NOTARY_KEYCHAIN  the keychain holding that profile (CI only).
set -euo pipefail
APP="${1:?usage: sign-macos.sh APP OUT.zip}"
ZIP="${2:?usage: sign-macos.sh APP OUT.zip}"

pack() { # no resource forks: they would turn into stray ._ files
  rm -f "$1"
  ditto -c -k --norsrc --keepParent "$APP" "$1"
}

if [ -z "${MACOS_SIGN_IDENTITY:-}" ]; then
  codesign --force --sign - "$APP"
  pack "$ZIP"
  echo "Made $ZIP (ad-hoc signature: set MACOS_SIGN_IDENTITY to sign)"
  exit 0
fi

# Notarization needs the hardened runtime and a secure timestamp.
codesign --force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY" "$APP"
codesign --verify --strict --deep "$APP"

if [ -z "${MACOS_NOTARY_PROFILE:-}" ]; then
  pack "$ZIP"
  echo "Made $ZIP (signed, NOT notarized: set MACOS_NOTARY_PROFILE)"
  exit 0
fi

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
CREDENTIALS=(--keychain-profile "$MACOS_NOTARY_PROFILE")
[ -z "${MACOS_NOTARY_KEYCHAIN:-}" ] || CREDENTIALS+=(--keychain "$MACOS_NOTARY_KEYCHAIN")
pack "$WORK/upload.zip"
# Read the answer rather than the exit code, which can be 0 when Apple says no.
xcrun notarytool submit "$WORK/upload.zip" "${CREDENTIALS[@]}" --wait 2>&1 | tee "$WORK/notary.log" || true
if ! grep -q "status: Accepted" "$WORK/notary.log"; then
  ID=$(awk '$1 == "id:" { print $2; exit }' "$WORK/notary.log")
  [ -z "$ID" ] || xcrun notarytool log "$ID" "${CREDENTIALS[@]}" >&2 || true
  echo "error: Apple did not notarize $APP" >&2
  exit 1
fi
xcrun stapler staple "$APP"
spctl --assess --type execute --verbose=2 "$APP"
pack "$ZIP"
echo "Made $ZIP (signed and notarized)"

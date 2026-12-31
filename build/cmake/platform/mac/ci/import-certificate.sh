#!/bin/bash
# Imports the Developer ID certificate to a temporary keychain and prints its identity.
#
# Usage: import-certificate.sh <keychain>
# Environment: MACOS_CERTIFICATE_P12 (base64), MACOS_CERTIFICATE_PASSWORD
set -euo pipefail

KEYCHAIN="$1"

for NAME in MACOS_CERTIFICATE_P12 MACOS_CERTIFICATE_PASSWORD; do
    if [ -z "${!NAME:-}" ]; then
        echo "::error::Secret $NAME is not set in the macos-release environment." >&2
        exit 1
    fi
done

KEYCHAIN_PASSWORD=$(uuidgen)
CERTIFICATE_DIR=$(mktemp -d)
trap 'rm -rf "$CERTIFICATE_DIR"' EXIT

printf '%s' "$MACOS_CERTIFICATE_P12" | base64 --decode > "$CERTIFICATE_DIR/certificate.p12"

{
    security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
    security set-keychain-settings -lut 21600 "$KEYCHAIN"
    security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
    security import "$CERTIFICATE_DIR/certificate.p12" -f pkcs12 -k "$KEYCHAIN" \
        -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
    security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN" > /dev/null
    # codesign searches just the listed keychains.
    security list-keychains -d user -s "$KEYCHAIN" login.keychain-db
} >&2

IDENTITY=$(security find-identity -v -p codesigning "$KEYCHAIN" |
    awk '/"Developer ID Application: / && !found { print $2; found = 1 }')
if [ -z "$IDENTITY" ]; then
    echo "::error::The certificate is not a valid Developer ID Application with a private key." >&2
    exit 1
fi
echo "$IDENTITY"

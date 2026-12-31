#!/bin/bash
# Sends a file to the Apple notary service and waits for the result.
#
# Usage: notarize.sh <file>
# Environment: NOTARY_KEY_P8, NOTARY_KEY_ID, NOTARY_ISSUER_ID
set -euo pipefail

FILE="$1"

for NAME in NOTARY_KEY_P8 NOTARY_KEY_ID NOTARY_ISSUER_ID; do
    if [ -z "${!NAME:-}" ]; then
        echo "::error::Secret $NAME is not set in the macos-release environment." >&2
        exit 1
    fi
done

KEY_DIR=$(mktemp -d)
trap 'rm -rf "$KEY_DIR"' EXIT
printf '%s\n' "$NOTARY_KEY_P8" > "$KEY_DIR/key.p8"
CREDENTIALS=(--key "$KEY_DIR/key.p8" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER_ID")

# The result is checked below, a rejected file does not have to be reported by the exit code.
xcrun notarytool submit "$FILE" "${CREDENTIALS[@]}" \
    --wait --timeout 60m --output-format json > "$KEY_DIR/result.json" || true
cat "$KEY_DIR/result.json"
echo

STATUS=$(plutil -extract status raw -o - "$KEY_DIR/result.json" || true)
if [ "$STATUS" != "Accepted" ]; then
    SUBMISSION=$(plutil -extract id raw -o - "$KEY_DIR/result.json" || true)
    xcrun notarytool log "$SUBMISSION" "${CREDENTIALS[@]}" || true
    echo "::error::$(basename "$FILE") was not notarized."
    exit 1
fi

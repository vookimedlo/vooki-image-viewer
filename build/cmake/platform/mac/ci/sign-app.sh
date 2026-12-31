#!/bin/bash
# Signs the application bundle from the inside out.
#
# Usage: sign-app.sh <VookiImageViewer.app> <identity>
# The identity "-" creates an ad hoc signature, which is good enough for a local run only.
set -euo pipefail

APP="$1"
IDENTITY="$2"

OPTIONS=(--force --sign "$IDENTITY")
if [ "$IDENTITY" != "-" ]; then
    # Both are required by the notarization.
    OPTIONS+=(--options runtime --timestamp)
fi

find "$APP/Contents" -type f \( -name "*.dylib" -o -name "*.so" \) -print0 |
    while IFS= read -r -d '' LIBRARY; do
        codesign "${OPTIONS[@]}" "$LIBRARY"
    done

for FRAMEWORK in "$APP/Contents/Frameworks/"*.framework; do
    codesign "${OPTIONS[@]}" "$FRAMEWORK"
done

codesign "${OPTIONS[@]}" "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

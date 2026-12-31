#!/bin/bash
# Creates a disk image. The layout is written directly, so the Finder is not needed.
#
# Usage: create-dmg.sh <VookiImageViewer.app> <output.dmg>
set -euo pipefail

CI_DIR=$(cd "$(dirname "$0")" && pwd)
SOURCE_DIR=$(cd "$CI_DIR/../../../../.." && pwd)

python3 -m dmgbuild \
    -s "$CI_DIR/dmg-settings.py" \
    -D app="$1" \
    -D icon="$SOURCE_DIR/src/resource/openclipart/vookiimageviewericon.icns" \
    -D background="$CI_DIR/../support/vookiimageviewer-dmg-bg.png" \
    "VookiImageViewer" "$2"

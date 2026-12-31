#!/bin/sh
SCRIPT_DIR=$(cd "$(dirname "$0")" && pwd)
cd "$SCRIPT_DIR"/../../../../../vooki-image-viewer-build

set -e

LANG="C"

ZIP_NAME="VookiImageViewer-brew-macos.zip"
ZIP_PATH="./$ZIP_NAME"

rm -f "$ZIP_PATH" || true
ditto -c -k --sequesterRsrc --keepParent build/build/cmake/VookiImageViewer.app $ZIP_PATH
echo "$ZIP_NAME was created."
SHASUM=$(shasum -ba 256 $ZIP_PATH)
echo "$SHASUM"

"$SCRIPT_DIR/create-cask.sh" build/build/cmake/VookiImageViewer.app "$ZIP_PATH" ./vookiimageviewer-macos.rb

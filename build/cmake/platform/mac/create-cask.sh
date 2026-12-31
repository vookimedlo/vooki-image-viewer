#!/bin/bash
# Creates a Homebrew cask for the zipped application.
#
# Usage: create-cask.sh <VookiImageViewer.app> <VookiImageViewer-brew-macos.zip> <output.rb>
set -euo pipefail

PLIST_FILE="$1/Contents/Info.plist"
ZIP_PATH="$2"
CASK_PATH="$3"

VERSION=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$PLIST_FILE")
MINIMUM_VERSION=$(/usr/libexec/PlistBuddy -c "Print LSMinimumSystemVersion" "$PLIST_FILE")
SHA=$(shasum -a 256 "$ZIP_PATH" | cut -d ' ' -f 1)

# Names are defined by the Homebrew, see MacOSVersion::RELEASES.
case "${MINIMUM_VERSION%%.*}" in
    15) MINIMUM_NAME="sequoia" ;;
    26) MINIMUM_NAME="tahoe" ;;
    27) MINIMUM_NAME="golden_gate" ;;
    *)
        echo "Homebrew name of the macOS $MINIMUM_VERSION is not known, add it to $0" >&2
        exit 1
        ;;
esac

cat > "$CASK_PATH" <<EOF
cask 'vookiimageviewer-macos' do
version '$VERSION'
url 'https://github.com/vookimedlo/vooki-image-viewer/releases/download/v$VERSION/VookiImageViewer-brew-macos.zip'
sha256 '$SHA'

name 'VookiImageViewer'
homepage "https://github.com/vookimedlo/vooki-image-viewer"

depends_on macos: :$MINIMUM_NAME

app 'VookiImageViewer.app'
desc "Image viewer"
end
EOF

echo "Homebrew CASK file was created."

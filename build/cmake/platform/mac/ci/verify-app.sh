#!/bin/bash
# Checks that the application bundle can be distributed.
#
# Usage: verify-app.sh <VookiImageViewer.app> [--notarized]
set -euo pipefail

APP="$1"
PLIST_FILE="$APP/Contents/Info.plist"
FAILED=0

fail() {
    echo "::error::$1"
    FAILED=1
}

property() {
    /usr/libexec/PlistBuddy -c "Print $1" "$PLIST_FILE" 2> /dev/null || true
}

MINIMUM_VERSION=$(property LSMinimumSystemVersion)
echo "Version $(property CFBundleShortVersionString) ($(property CFBundleVersion)), macOS $MINIMUM_VERSION or newer"
for NAME in CFBundleShortVersionString CFBundleVersion LSMinimumSystemVersion; do
    [ -n "$(property $NAME)" ] || fail "$NAME is empty"
done

COUNT=0
while IFS= read -r -d '' FILE; do
    [[ "$(file -b "$FILE")" == *Mach-O* ]] || continue
    COUNT=$((COUNT + 1))
    NAME="${FILE#"$APP"/Contents/}"

    ARCHS=$(lipo -archs "$FILE")
    for ARCH in x86_64 arm64; do
        [[ " $ARCHS " == *" $ARCH "* ]] || fail "$NAME does not support $ARCH"
    done

    # Dependencies are indented, other lines contain a name of the inspected file.
    FOREIGN=$(otool -L "$FILE" | awk '/^\t/ { print $1 }' |
        grep -vE '^(@rpath|@executable_path|@loader_path|/usr/lib|/System/Library)/' | sort -u || true)
    [ -z "$FOREIGN" ] || fail "$NAME depends on libraries outside the bundle: $FOREIGN"
done < <(find "$APP/Contents" -type f -print0)
echo "$COUNT binaries were checked"
[ "$COUNT" -gt 0 ] || fail "There are no binaries in the bundle"

while read -r VERSION; do
    [ "$VERSION" = "$MINIMUM_VERSION" ] ||
        fail "The application is built for macOS $VERSION, but Info.plist requires $MINIMUM_VERSION"
done < <(vtool -show-build "$APP/Contents/MacOS/VookiImageViewer" | awk '$1 == "minos" { print $2 }')

for PLUGIN in imageformats/libvooki_kimg_jxl.so imageformats/libvooki_raw_thumb.so \
    imageformats/libqmacheif.dylib imageformats/libqwebp.dylib platforms/libqcocoa.dylib; do
    [ -f "$APP/Contents/PlugIns/$PLUGIN" ] || fail "$PLUGIN is missing"
done

codesign --verify --deep --strict "$APP" || fail "The signature is not valid"

if [ "${2:-}" = "--notarized" ]; then
    SIGNATURE=$(codesign --display --verbose=4 "$APP" 2>&1)
    echo "$SIGNATURE"
    [[ "$SIGNATURE" == *"Authority=Developer ID Application: "* ]] || fail "The application is not signed by a Developer ID"
    [[ "$SIGNATURE" == *"(runtime)"* ]] || fail "The hardened runtime is not enabled"
    xcrun stapler validate "$APP" || fail "The notarization ticket is missing"
    # Just an information, the Gatekeeper might be turned off on a runner.
    spctl --assess --type execute --verbose=2 "$APP" || true
fi

exit "$FAILED"

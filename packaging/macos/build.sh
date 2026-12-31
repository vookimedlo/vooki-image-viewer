#!/bin/sh
# Sestaví VookiImageViewer.app pro oba procesory a zabalí ji do ZIP a DMG ve složce dist.
# S proměnnou DEVELOPER_IDENTITY_VOOKIIMAGEVIEWER aplikaci i podepíše.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
manifest="$root/solidcraft-ui/Cargo.toml"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$manifest" | head -n 1)
# Stejné minimum jako u verze s Qt.
export MACOSX_DEPLOYMENT_TARGET=26.0

for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked --manifest-path "$manifest" --target "$target"
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/dmg/VookiImageViewer.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$root/dist"
lipo -create -output "$app/Contents/MacOS/VookiImageViewer" \
    "$root/solidcraft-ui/target/aarch64-apple-darwin/release/VookiImageViewer" \
    "$root/solidcraft-ui/target/x86_64-apple-darwin/release/VookiImageViewer"
cp "$root/packaging/icon/vookiimageviewericon.icns" "$root/LICENSE" "$app/Contents/Resources/"
sed -e "s/@VERSION@/$version/" -e "s/@MINIMUM@/$MACOSX_DEPLOYMENT_TARGET/" \
    "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

# Bez podpisu od Applu dostane aplikace aspoň místní podpis, jinak by na ARM nešla spustit.
if [ -n "${DEVELOPER_IDENTITY_VOOKIIMAGEVIEWER:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$DEVELOPER_IDENTITY_VOOKIIMAGEVIEWER" "$app"
else
    codesign --force --sign - "$app"
fi
codesign --verify --strict --verbose "$app"

name="VookiImageViewer-$version-macos"
rm -f "$root/dist/$name.zip" "$root/dist/$name.dmg"
ditto -c -k --sequesterRsrc --keepParent "$app" "$root/dist/$name.zip"
ln -s /Applications "$work/dmg/Applications"
hdiutil create -volname VookiImageViewer -srcfolder "$work/dmg" -fs HFS+ -format ULFO "$root/dist/$name.dmg"
ls -l "$root/dist"

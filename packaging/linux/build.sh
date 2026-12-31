#!/bin/sh
# Sestaví balíčky DEB a RPM do složky dist. Potřebuje cargo-deb a cargo-generate-rpm.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root/solidcraft-ui"
cargo build --release --locked
mkdir -p "$root/dist"
cargo deb --no-build --no-strip --output "$root/dist/"
cargo generate-rpm --auto-req auto --output "$root/dist/"
ls -l "$root/dist"

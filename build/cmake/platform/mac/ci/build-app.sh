#!/bin/bash
# Builds the universal (x86_64 & arm64) application bundle including its 3rd-party libraries.
#
# Usage: build-app.sh <source directory> <build directory>
# QT_ROOT_DIR has to point to the official Qt, the one from the Homebrew is not universal.
set -euo pipefail

SOURCE_DIR="$1"
BUILD_DIR="$2"
JOBS=$(sysctl -n hw.ncpu)

# Homebrew libraries contain just one architecture, do not let the 3rd-party libraries find them.
export PKG_CONFIG_LIBDIR="$BUILD_DIR/EPs/install/lib/pkgconfig"

generate() {
    cmake -S "$SOURCE_DIR" -B "$BUILD_DIR" \
        -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_PREFIX_PATH="$QT_ROOT_DIR" \
        -DAPPLE_FAT_ARCH=ON \
        -DBUILD_DEPENDENCIES="$1"
}

echo "== Building external projects"
generate ON
make -C "$BUILD_DIR" -j"$JOBS"

# Keep just the 3rd-party libraries, everything else is generated again.
find "$BUILD_DIR" -mindepth 1 -maxdepth 1 ! -name EPs -exec rm -rf {} +

echo "== Building the application"
generate OFF
make -C "$BUILD_DIR" -j"$JOBS" install

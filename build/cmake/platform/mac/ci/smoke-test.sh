#!/bin/bash
# Checks that the application starts and keeps running on both architectures.
#
# Usage: smoke-test.sh <VookiImageViewer.app>
# Qt used by the build has to be hidden first, otherwise a missing library would not be noticed.
set -euo pipefail

BINARY="$1/Contents/MacOS/VookiImageViewer"

run() {
    echo "== Starting $1"
    arch "-$1" "$BINARY" &
    PID=$!
    sleep 15
    if ! kill -0 "$PID" 2> /dev/null; then
        STATUS=0
        wait "$PID" || STATUS=$?
        echo "::error::The $1 application exited with $STATUS."
        exit 1
    fi
    kill "$PID"
    wait "$PID" 2> /dev/null || true
    echo "The $1 application is running."
}

run arm64
if arch -x86_64 /usr/bin/true 2> /dev/null; then
    run x86_64
else
    echo "::warning::Rosetta is not installed, the x86_64 application was not started."
fi

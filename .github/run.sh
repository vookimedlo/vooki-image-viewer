#!/bin/bash
# Spustí příkaz a při chybě ukáže konec jeho výpisu přímo na stránce běhu.
log=$(mktemp)
"$@" 2>&1 | tee "$log"
code=${PIPESTATUS[0]}
if [ "$code" != 0 ]; then
    text=$(perl -pe 's/\e\[[\d;]*m//g; s/\r//g' "$log" |
        grep -vE '^ *(Compiling|Checking|Downloading|Downloaded) |^test .* ok$' |
        tail -n 50 | tail -c 3500 | perl -pe 's/%/%25/g; s/\n/%0A/')
    echo "::error title=$1 $2::$text"
fi
exit "$code"

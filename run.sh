#!/bin/sh
set -eu
cd -- "$(dirname -- "$(readlink -f -- "$0")")"
if [ -x ./target/release/iphone-desk ]; then
    exec ./target/release/iphone-desk "$@"
elif [ -x ./target/debug/iphone-desk ]; then
    exec ./target/debug/iphone-desk "$@"
fi
echo 'Run ./setup.sh in the Mira directory first.' >&2
exit 1

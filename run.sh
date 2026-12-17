#!/bin/sh
set -eu
cd -- "$(dirname -- "$(readlink -f -- "$0")")"
if [ -x ./target/release/iphone-desk ]; then
    exec ./target/release/iphone-desk "$@"
elif [ -x ./target/debug/iphone-desk ]; then
    exec ./target/debug/iphone-desk "$@"
fi
echo '请先在 iphone-desk 目录运行 ./setup.sh' >&2
exit 1

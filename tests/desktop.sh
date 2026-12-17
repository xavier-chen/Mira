#!/bin/bash
# Simulate an iPhone only in a new, private Xvfb display.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d /tmp/iphone-desk-qa.XXXXXX)
export MIRA_NO_TRAY=1 XDG_DATA_HOME="$tmp" GDK_BACKEND=x11 SLINT_BACKEND=winit-software
unset WAYLAND_DISPLAY MIRA_ZOOM
Xvfb -displayfd 3 -nolisten tcp -screen 0 1280x900x24 3>"$tmp/number" &
server=$!
cleanup() {
    if [ -n "${app:-}" ]; then kill "$app" 2>/dev/null || true; fi
    kill "$server" 2>/dev/null || true
    rm -rf -- "$tmp"
}
trap cleanup EXIT
for i in {1..100}; do if [ -s "$tmp/number" ];then break;fi; sleep .05;done
test -s "$tmp/number"
export DISPLAY=":$(cat "$tmp/number")"
export IPHONE_DESK_PYTHON="$PWD/tests/adapter.py"
"${1:-./target/debug/iphone-desk}" &
app=$!
python3 tests/exercise.py

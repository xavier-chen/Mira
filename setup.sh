#!/bin/bash
# Ubuntu 26.04. Build under the current account, without changing system services.
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null && [ -r "$HOME/.cargo/env" ]; then
    source "$HOME/.cargo/env"
fi
for tool in uv ip gst-inspect-1.0; do
    command -v "$tool" >/dev/null || { echo "Missing $tool. See README.md."; exit 1; }
done
for plugin in tsdemux srtsrc pipewiresink jpegdec avdec_h264 avdec_h265 videoflip h264parse h265parse; do
    gst-inspect-1.0 "$plugin" >/dev/null || { echo "Missing GStreamer plugin $plugin"; exit 1; }
done
if [ ! -x .venv/bin/python ]; then uv venv --python 3.13 .venv; fi
uv pip install --python .venv/bin/python -r requirements.lock
if [ ! -x target/release/iphone-desk ] || [ "${1:-}" = --build ]; then
    pkg-config --exists gstreamer-app-1.0 fontconfig || { echo "Install the GStreamer and Fontconfig development packages first."; exit 1; }
    cargo build --release --locked
fi
./scripts/launcher.sh
echo 'Find Mira in your application launcher or run ./run.sh.'

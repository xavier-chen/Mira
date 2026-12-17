# Mira · 映屿

Mirror and control an unlocked iPhone over Wi-Fi from Ubuntu. Click and drag, swipe with a trackpad, or type directly from your keyboard. Hover near an edge to reveal the controls above the phone.

[中文](../README.md) · [Download the 32-second demo](https://github.com/xavier-chen/Mira/releases/download/v0.1.0/Mira-Demo-zh-CN.mp4) · [English subtitles](Mira-Demo.en.srt) · [License](../LICENSE)

[![Mira on Ubuntu](mira.png)](https://github.com/xavier-chen/Mira/releases/tag/v0.1.0)

The video shows the actual Ubuntu client connected to a simulated phone. The travel journal is sample content. Wireless mirroring, taps and drags have been tested with a physical iPhone. Keyboard input and scrolling have been tested against a simulated device. Safari camera capture is experimental. Only the local video pipeline and PipeWire output have been verified.

## Build and run

The development machine runs Ubuntu 26.04 x86_64 with XWayland and PipeWire. Install [Rust](https://rustup.rs/) (tested with 1.100) and [uv](https://github.com/astral-sh/uv), then run:

```sh
sudo apt install git build-essential pkg-config libfontconfig1-dev libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev gstreamer1.0-tools gstreamer1.0-pipewire \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad \
  gstreamer1.0-libav libxkbcommon-x11-0 fonts-noto-cjk iproute2
git clone https://github.com/xavier-chen/Mira.git
cd Mira
./setup.sh
./run.sh
```

Run the scripts as your regular user. Setup creates a Python 3.13 environment for pymobiledevice3, builds the Rust application and installs a per-user launcher. If you move the directory, run `./scripts/launcher.sh` again. The current desktop UI is in Simplified Chinese.

## First connection

1. Join the same trusted Wi-Fi network on both devices. Enable Developer Mode on your iPhone. Keep it unlocked.
2. Select **无线配对** in Mira. Under Developer settings on iPhone, open Paired Macs and select Mira. Enter the code on the phone. The first connection downloads a developer image and requests signing from Apple.
3. Click **连接 iPhone**. Use the mouse, a two-finger scroll gesture, or click a field and type. Scrolling translates to a single drag on the phone. Pinch and rotation gestures are not supported.
4. Hover near the phone edge, right-click or press Esc to show the toolbar. The power button disconnects. Hiding to the tray keeps the session running.

## Privacy and limits

Pairing records and keys are stored in `~/.local/share/iphone-desk` by default. Never publish that directory, pairing codes or camera QR codes. Mirror control listens on loopback. Camera mode is separate and uses a local network address. Safari requires explicit camera permission and an open foreground tab. Stop if you cannot verify the device or certificate. No audio forwarding, locked-device control or notification sync is provided.

Mira is an independent project unaffiliated with Apple or Canonical. Compatibility depends on iOS developer services. The source is licensed under [GPL-3.0-only](../LICENSE). Third-party components retain their own licenses.

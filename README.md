# Mira

**Mirror and control your iPhone over Wi-Fi from Ubuntu.** Click and drag with a mouse, swipe with two fingers on a trackpad, and type from your computer keyboard. The toolbar appears above the phone, keeping the full screen available for interaction.

<a href="docs/README.zh-CN.md"><img src="docs/zh-cn.png" width="124" height="36" alt="中文介绍"></a>

[Download the 32-second demo (MP4)](https://github.com/xavier-chen/Mira/releases/download/v0.1.1/Mira-Demo-en.mp4) · [Releases](https://github.com/xavier-chen/Mira/releases) · [Installation](#installation) · [License](LICENSE)

<a href="https://github.com/xavier-chen/Mira/releases/download/v0.1.1/Mira-Demo-en.mp4">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/mira.png">
    <img width="960" src="docs/preview.webp" alt="Mira on Ubuntu connecting to a simulated iPhone, swiping between pages, typing a note and adjusting the volume above the screen">
  </picture>
</a>

The demo records the Ubuntu client with simulated phone content. Scroll events drive the swipes. The final scene shows the experimental webcam setup screen. [English captions](docs/Mira-Demo.en.srt) are available separately.

## What works

| Feature | Tested on |
| --- | --- |
| Wireless pairing, mirroring, taps and drags | A physical iPhone and Ubuntu 26.04 |
| Two-finger scrolling, keyboard input and the toolbar | A simulated device on an isolated desktop |
| English and Simplified Chinese interfaces | Desktop interaction tests in both languages |
| Experimental webcam mode | Local video pipeline and PipeWire output. Live capture from iPhone Safari still needs end-to-end testing. |

Mira requires an unlocked iPhone with Developer Mode enabled. Use only trusted networks and devices you have permission to control. Compatibility depends on iOS developer services and may change with iOS updates.

## Installation

The development setup uses Ubuntu 26.04 x86_64, PipeWire and XWayland. Install [Rust](https://rustup.rs/) (tested with 1.100) and [uv](https://github.com/astral-sh/uv), then install the system packages and build Mira.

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

Run the scripts as your regular user. Setup creates a Python 3.13 environment for pymobiledevice3, builds the Rust client and adds a per-user launcher. It needs internet access on the first run. If you move the project, run `./scripts/launcher.sh` again.

Mira follows your desktop language and defaults to English for unsupported locales. To override the language, quit any running instance from the tray and launch with `MIRA_LANG=en ./run.sh` or `MIRA_LANG=zh ./run.sh`. The Safari sender follows the browser language.

## Connect your iPhone

1. Join the same trusted Wi-Fi network on both devices. Enable Developer Mode on the iPhone, then keep it unlocked.
2. Select **Pair over Wi-Fi** in Mira. On the iPhone, open **Settings → Developer → Paired Macs**, choose **Mira** and enter the pairing code on the phone. The pairing window lasts up to three minutes.
3. Select **Connect iPhone**. The first connection downloads a developer image and requests signing from Apple. You can reconnect later from the tray or with `./run.sh --connect`.

If discovery fails, check that your Wi-Fi allows devices to communicate with each other. If the screen stays blank, unlock the phone and close any apps using the camera or microphone.

## Controls

| Action | How to use it |
| --- | --- |
| Tap, hold or drag | Use the left mouse button on the phone screen. |
| Change pages or scroll | Place the pointer over the phone and swipe with two fingers. Scrolling follows the system direction and maps to one continuous drag. Pinch and rotation gestures are unsupported. |
| Type | Click a text field. Letters, numbers, common punctuation, arrow keys, Enter and Backspace go directly to the phone. Ctrl + Space requests an input language change. Mira does not read or write the clipboard. |
| Show the toolbar | Move to an edge, right-click or press Esc. Use Home, volume, mode switch, disconnect, window drag, hide or settings. Move to the center to hide the toolbar. |
| Change size | Open settings and select Small, Medium or Large. You can also start with `MIRA_ZOOM=85` or `MIRA_ZOOM=115`. |
| Use the tray | On desktops with StatusNotifierItem support, show, hide, connect, disconnect or quit Mira. Hiding the window keeps the session running. |

## Experimental webcam mode

Switching to webcam mode ends the mirror session. Choose **Use as webcam** or launch with `./run.sh --camera`. Select **Start receiver**, scan the QR code on your iPhone and verify the address. Safari uses a temporary local certificate. Stop if you cannot verify the destination or certificate. Keep Safari in the foreground and grant camera access only when ready to share.

The target PipeWire source is `iPhone-Desk` at 1280 × 720 and 30 fps. Actual frame rate depends on capture and network conditions. Audio stays on the computer. Use **Test virtual camera** in settings to send a test pattern to `Desk-Test` without using a camera. Moblin is an optional encrypted SRT sender. In Moblin, select the imported **iPhone Desk** stream and tap **Go Live**.

## Privacy and limits

- Pairing records and keys live in `~/.local/share/iphone-desk` by default. Keep that directory, pairing codes and camera QR codes private. To revoke trust, also remove the pairing on your iPhone.
- Mirror control binds to loopback. Camera mode uses a local network address on TCP 9711 for Safari or UDP 9710 for Moblin. Video frames are not saved to disk. Other local applications with access to the virtual camera can read its output.
- Locked-device control, audio forwarding and notification sync are unsupported.

## Development

Rust handles sessions, input and GStreamer pipelines. [Slint](https://github.com/slint-ui/slint) renders the desktop window. [pymobiledevice3](https://github.com/doronz88/pymobiledevice3) runs in a separate process. The binary and data directory retain the original name `iphone-desk` for compatibility with existing pairings.

Install `xvfb`, `x11-utils`, `libxtst6`, `python3-gi` and `gir1.2-gstreamer-1.0` for the isolated desktop tests.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
MIRA_LANG=en ./tests/desktop.sh ./target/release/iphone-desk
MIRA_LANG=zh ./tests/desktop.sh ./target/release/iphone-desk
./run.sh --self-test
```

The desktop tests use Xvfb and a simulated device. The media self-test uses a loopback stream and reads five test frames from PipeWire. Run `./scripts/package.sh` after a release build to create a local archive under `dist/`.

Issues and pull requests are welcome. Include your OS version, desktop environment, steps to reproduce and whether you used a real or simulated device. Remove private screen content, network addresses, device IDs, pairing codes and QR codes before posting.

## License

Mira is licensed under [GPL-3.0-only](LICENSE). Third-party dependencies retain their own licenses. Mira is an independent project unaffiliated with Apple or Canonical.

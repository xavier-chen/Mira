# 映屿 · Mira

**在 Ubuntu 上通过 Wi-Fi 查看和操作 iPhone。** 同一局域网内配对后，用鼠标点按、触控板翻页、电脑键盘输入。工具栏只在手机画面外侧出现。

[English](../README.md) · [下载英文演示（32 秒）](https://github.com/xavier-chen/Mira/releases/download/v0.1.1/Mira-Demo-en.mp4) · [版本发布](https://github.com/xavier-chen/Mira/releases/tag/v0.1.1) · [许可证](../LICENSE)

<a href="https://github.com/xavier-chen/Mira/releases/tag/v0.1.1">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="mira.png">
    <img width="960" src="preview.webp" alt="映屿桌面端演示，依次连接模拟设备、左右翻页、键盘输入和使用屏幕外工具栏">
  </picture>
</a>

视频录自映屿的 Ubuntu 客户端。手机内容由本地模拟设备提供，手势通过滚动事件演示。视频末尾仅展示无线摄像头的入口。

## 适用范围

| 功能 | 当前进度 |
| --- | --- |
| 无线镜像、点按与拖动 | 在 Ubuntu 26.04 和已配对的 iPhone 上完成真机测试 |
| 键盘输入、双指滚动、屏幕外工具栏 | 已通过模拟设备测试。不同触控板的方向和灵敏度可能有差异 |
| 系统托盘 | 可显示窗口、连接、收起、断开或退出。需要桌面支持 StatusNotifierItem |
| 无线摄像头 | 实验功能。已验证本地视频管线和 PipeWire 输出，尚未完成 iPhone Safari 端到端测试 |

映屿是独立开源项目，与 Apple 和 Canonical 无关联。需要 iPhone 开启开发者模式并保持解锁。只在你信任的网络和获准控制的设备上使用。项目使用开发者服务，系统更新可能影响兼容性。

## 安装

目标环境为 Ubuntu 26.04 x86_64、X11 或带 XWayland 的桌面、PipeWire。先准备 [Rust](https://rustup.rs/)（开发使用 1.100）和 [uv](https://github.com/astral-sh/uv)，再安装所需的系统包。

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

安装脚本使用 uv 创建 Python 3.13 虚拟环境、安装锁定的依赖、编译 Rust 客户端并写入当前用户的桌面启动器。首次安装需要联网。请以普通用户身份运行脚本。移动项目后重新运行 `./scripts/launcher.sh` 即可更新启动器。

## 使用

桌面界面跟随系统语言，支持英文和简体中文。需要手动选择时，请从托盘退出正在运行的映屿，再执行 `MIRA_LANG=zh ./run.sh`（中文）或 `MIRA_LANG=en ./run.sh`（英文）。Safari 端跟随手机浏览器的语言。

在 GNOME 应用中搜索「映屿」或 Mira。已经配对的手机只需解锁、连上同一 Wi-Fi，再点「连接 iPhone」。可以用托盘的手机图标随时显示、连接、断开或退出。隐藏不会断开或终止摄像头共享，要结束共享请点电源图标或在托盘选择断开。

- **首次配对**。在 iPhone 设置里开启开发者模式并按提示确认。电脑点「无线配对」。手机上进入「开发者」里的「已配对的 Mac」，选择 Mira（旧版名为 iPhone Desk）。只在你自己的 iPhone 上输入窗口显示的六位码。配对广播最长持续 3 分钟。只在可信网络中使用。应用默认连接本地最近配对的设备。
- **操作**。左键点按、按住拖动、长按。点击手机画面后直接用键盘输入字母、数字、常用标点，支持方向键、回车和退格。Ctrl + 空格给手机发切换输入法的键位。中文可通过 iPhone 自己的拼音键盘输入，尚未验证所有键盘布局。电脑的输入法组合文本不会自动发送。不读写剪贴板。
- **双指滑动**。把指针放在手机画面里，在 Ubuntu 触控板上双指左右滑动翻页，或上下滑动滚动列表，无需按住鼠标。方向跟随系统的滚动设置。要从左边缘返回，可先把指针移到画面最左侧再向右滑。映屿把滚动事件转换成 iPhone 上的一次单指拖动，鼠标滚轮也能用。暂不支持双指捏合或旋转。
- **屏幕上方的快捷键**。指针靠近画面边缘、移到手机上方、右键或按 Esc 时显示。左边依次是主屏幕、音量减、音量加、切换模式和断开。右边可拖动窗口、收起、打开设置。移回画面中间后自动隐藏。工具栏有独立空间，显隐时画面大小和点击位置保持不变。可在设置中切换三档大小，也可用 `MIRA_ZOOM=85 ./run.sh` 或 `MIRA_ZOOM=115 ./run.sh` 以小号或大号启动。
- **摄像头**。点击摄像头图标或从托盘选择「无线摄像头」，等待镜像停止，再点「开启无线接收」。用 iPhone 系统相机扫码，在 Safari 打开。只在可信 Wi-Fi 中使用，核对电脑显示的地址。连接使用临时自签名 HTTPS 证书，iOS 可能提示无法验证服务器。若无法确认对端，不要继续。不要安装根证书或关闭系统安全设置。点「共享摄像头」并允许相机，建议横放手机。支持切换前后摄像头。保持页面在前台，离开页面、锁屏或点停止会释放相机。再次连接时重新扫码。
- **视频应用**。收到画面后选择 PipeWire 视频源 `iPhone-Desk`，输出 1280 × 720、30 fps。实际采集帧率受手机和网络影响。只输出画面，会议软件继续使用电脑麦克风。先停止镜像才能使用相机。手机端不会被静默唤醒。相机需要用户授权。
- **可选备用输入**。若 Safari 无法访问摄像头，可在摄像头设置里选 Moblin。用 [Moblin](https://apps.apple.com/app/id6466745933) 导入电脑显示的配置码，确认目标是本机局域网地址后，在已导入的 iPhone Desk 流上点 Go Live。使用 H.264 / MPEG-TS 和加密 SRT。每台电脑保存独立密钥，不要分享二维码。
- **测试图**。摄像头页右上角设置里点「测试虚拟摄像头」，视频应用选择 `Desk-Test`。该模式只发彩条。

## 边界和数据

镜像使用 [pymobiledevice3 的无线配对](https://doronz88.github.io/pymobiledevice3/master/cli/remote/)和[开发者显示服务](https://doronz88.github.io/pymobiledevice3/latest/guides/screen-mirroring/)。首连需要联网获取开发者映像和 Apple 签名。只在挂载开发者映像的子进程中将 gs.apple.com 放入 no_proxy，避免本地代理中止签名请求。当前不支持 macOS 的锁屏代操作、系统通知同步或音频转发。真机开发者服务运行时 iOS 会限制相机和麦克风。手机与电脑之间无需 USB。

控制接口只绑定 127.0.0.1，使用每次随机生成的口令。配对依赖 mDNS 和临时 TCP 端口。相机监听当前选择的私网 IPv4 地址，Safari 模式为 TCP 9711，Moblin 模式为 UDP 9710。Safari 的令牌和 TLS 密钥只在本次接收期间有效。视频帧不写入文件。虚拟摄像头对本机有访问权限的视频客户端可见。

默认数据目录为 `~/.local/share/iphone-desk`。其中的配对文件和密钥具有敏感权限，请勿上传。取消信任时还需在 iPhone 的开发者设置中移除对应配对。程序不会设置开机启动，不自动加载内核模块。

## 可选的 V4L2 摄像头输出

如果视频应用只列出 V4L2 设备，可以另行启用 [v4l2loopback](https://github.com/v4l2loopback/v4l2loopback/blob/main/README.md)。程序只写入名称严格为 iPhone-Desk 的虚拟节点，绝不会选择内置物理摄像头。以下为可选配置，需要管理员权限，并且仅适用于还没有加载该模块且 42 号设备空闲的情况。

```sh
sudo modprobe v4l2loopback video_nr=42 card_label=iPhone-Desk exclusive_caps=1
```

先启动视频源，再打开会议应用。此配置未在当前机器加载测试。

## 开发与测试

Rust 管理连接、托盘、输入事件和 GStreamer 管线。Slint 绘制窗口。Python 适配器在单独的进程中运行。可执行文件和数据目录沿用 `iphone-desk`，以便保留已有配对。使用 `./run.sh --connect` 可直接连接，使用 `./run.sh --camera` 进入相机模式。

运行桌面测试前安装 `xvfb x11-utils libxtst6 python3-gi gir1.2-gstreamer-1.0`，然后在项目根目录执行以下命令。

```sh
cargo build --release --locked
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
./run.sh --self-test
./tests/desktop.sh ./target/release/iphone-desk
```

最后一项用 Xvfb、xwininfo、libXtst、python3-gi 和 gir1.2-gstreamer-1.0 启动隔离的模拟设备，验证 HEVC 视频、无线配对界面、边缘点击、拖动、键盘、外部工具栏、横向和纵向滚动事件与断开。模拟测试不会接触真实手机。自测用本机回环传输 H.264 和静音 AAC，单独的 GStreamer 进程从 PipeWire 读取五帧。

## 本地打包

打包命令为 `./scripts/package.sh`。解压后进入 Mira 目录执行 `./setup.sh`。有预编译文件时会直接使用，仍需要 uv 联网安装 Python 适配器和上述系统运行依赖。要强制重新编译请使用 `./setup.sh --build`。压缩包不包含本机密钥、配对信息及个人数据。第三方依赖各自适用原有许可证。


## 贡献与许可

欢迎提交 issue 或 pull request。请附上系统版本、桌面环境和复现步骤，说明是真机还是模拟设备。提交前请移除设备标识、局域网地址、配对码、二维码和私密屏幕内容。涉及安全问题请先私下联系维护者。

源码使用 [GNU GPL v3.0 only](../LICENSE)。主要依赖包括 [Slint](https://github.com/slint-ui/slint)、[GStreamer](https://gstreamer.freedesktop.org/)、[pymobiledevice3](https://github.com/doronz88/pymobiledevice3) 和 [ksni](https://github.com/iovxw/ksni)。依赖保留各自的许可证。

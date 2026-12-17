#!/bin/sh
set -eu
cd -- "$(dirname -- "$0")/.."
root=$(pwd -P)
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$apps"
cat > "$apps/iphone-desk.desktop" <<END
[Desktop Entry]
Type=Application
Name=映屿 · Mira
Keywords=iPhone;Mira;镜像;摄像头;
Comment=无线控制 iPhone 或使用手机摄像头
Exec="$root/run.sh"
Icon=$root/ui/logo.svg
StartupWMClass=iphone-desk
Terminal=false
Categories=AudioVideo;Video;
END

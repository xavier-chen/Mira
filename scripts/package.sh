#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
test -x target/release/iphone-desk
mkdir -p dist
# Deliberately allowlist build inputs. Exclude all local state and the Python environment.
tar -czf dist/Mira-Ubuntu-26.04-x86_64.tar.gz --transform='s,^,Mira/,' \
   Cargo.lock Cargo.toml build.rs src ui scripts setup.sh run.sh README.md LICENSE requirements.lock \
   docs/mira.png docs/preview.webp docs/README.zh-CN.md docs/zh-cn.png docs/Mira-Demo.en.srt \
   tests/adapter.py tests/exercise.py tests/desktop.sh target/release/iphone-desk
sha256sum dist/Mira-Ubuntu-26.04-x86_64.tar.gz

#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
clang --target=armv7a-linux-gnueabihf -marm -nostdlib -static -fuse-ld=lld -Os -Wall -Wextra \
  -fno-stack-protector -fno-asynchronous-unwind-tables -fno-unwind-tables \
  -Wl,--gc-sections \
  shield_uhid.c -o shield-uhid
ls -lh shield-uhid
file shield-uhid

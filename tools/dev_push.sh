#!/bin/sh
# Fast local cross-compile & instant push to a rooted LG webOS TV over SSH (no GitHub release needed).
# Usage:
#   sh tools/dev_push.sh              incremental Rust build + hot-swap binary on TV (~3-5s)
#   sh tools/dev_push.sh --ipk        full .ipk build + install (use when assets/TV scripts changed)
#   sh tools/dev_push.sh --build-only cross-compile locally only (verify build without TV)
set -e
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tools/env.sh"

MODE=fast
for arg in "$@"; do
  case "$arg" in
    --ipk) MODE=ipk ;;
    --build-only) MODE=build ;;
    -h|--help) sed -n '2,6p' "$0"; exit 0 ;;
  esac
done

SDK=${WEBOS_SDK:-$HOME/toolchains/arm-webos-linux-gnueabi_sdk-buildroot}
[ -x "$SDK/bin/arm-webos-linux-gnueabi-gcc" ] || {
  echo "webOS SDK not found at $SDK." >&2
  exit 1
}

if [ "$MODE" = ipk ]; then
  [ -n "$LUMEN_TV_HOST" ] || { echo "LUMEN_TV_HOST is not set in .env (e.g. LUMEN_TV_HOST=root@192.168.1.50)" >&2; exit 1; }
  LUMEN_OVERLAY=1 LUMEN_LAUNCH=1 LUMEN_PRIVATE=0 sh "$ROOT/tools/deploy_native.sh"
  exit 0
fi

TARGET=armv7-unknown-linux-gnueabi
export CC_armv7_unknown_linux_gnueabi="$SDK/bin/arm-webos-linux-gnueabi-gcc"
export AR_armv7_unknown_linux_gnueabi="$SDK/bin/arm-webos-linux-gnueabi-ar"
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER="$SDK/bin/arm-webos-linux-gnueabi-gcc"
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_RUSTFLAGS="${LUMEN_RUSTFLAGS--C target-feature=+vfp3,+neon,-soft-float}"
export LUMEN_SYSROOT="$SDK/arm-webos-linux-gnueabi/sysroot"
export LUMEN_SDL_INCLUDE="$LUMEN_SYSROOT/usr/include/SDL2"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/native/lumen/build/target}"

FEATURES=webos
[ "$LUMEN_DEV" = 0 ] || FEATURES=webos,dev

echo "==> Building Lumen Native ($TARGET, features=$FEATURES)..."
(cd "$ROOT/native/lumen" && cargo build --release --locked --target "$TARGET" --features "$FEATURES")
BIN="$CARGO_TARGET_DIR/$TARGET/release/lumen"
echo "==> Built: $BIN ($(du -h "$BIN" | cut -f1))"

[ "$MODE" = build ] && exit 0

[ -n "$LUMEN_TV_HOST" ] || {
  echo "LUMEN_TV_HOST is not set. Create $ROOT/.env with: LUMEN_TV_HOST=root@<tv-ip>" >&2
  exit 1
}

APPS=/media/developer/apps/usr/palm/applications
NATIVE=$APPS/com.samrenfrew.lumen.native
OVERLAY=$APPS/com.samrenfrew.lumen.native.overlay

echo "==> Uploading binary, aerial.html, TV scripts, and 60-homehook to $LUMEN_TV_HOST..."
scp -q "$BIN" "$LUMEN_TV_HOST:/tmp/lumen.dev.bin"
scp -q "$ROOT/tools/tv/aerial.html" "$LUMEN_TV_HOST:/tmp/aerial.dev.html"
scp -q "$ROOT/tools/tv/home-setup.sh" "$LUMEN_TV_HOST:/tmp/home-setup.dev.sh"
scp -q "$ROOT/tools/tv/watch.sh" "$LUMEN_TV_HOST:/tmp/watch.dev.sh"
scp -q "$ROOT/tools/tv/home.sh" "$LUMEN_TV_HOST:/tmp/home.dev.sh"
scp -q "$ROOT/tools/tv/gear.sh" "$LUMEN_TV_HOST:/tmp/gear.dev.sh"
scp -q "$ROOT/tools/tv/shield-pointer.sh" "$LUMEN_TV_HOST:/tmp/shield-pointer.dev.sh"
scp -q "$ROOT/tools/tv/shield-pointer.py" "$LUMEN_TV_HOST:/tmp/shield-pointer.dev.py"
scp -q "$ROOT/tools/tv/shield-uhid" "$LUMEN_TV_HOST:/tmp/shield-uhid.dev"
scp -q "$ROOT/tools/tv/60-homehook" "$LUMEN_TV_HOST:/tmp/60-homehook.dev"

echo "==> Swapping binary, syncing scripts, and relaunching Lumen..."
ssh -o BatchMode=no "$LUMEN_TV_HOST" "
  set -e
  [ -d '$NATIVE' ] || { echo 'Lumen Native is not installed on the TV yet (run with --ipk first)' >&2; rm -f /tmp/lumen.dev.bin /tmp/aerial.dev.html /tmp/home-setup.dev.sh /tmp/watch.dev.sh /tmp/home.dev.sh /tmp/gear.dev.sh /tmp/shield-pointer.dev.sh /tmp/shield-pointer.dev.py /tmp/shield-uhid.dev /tmp/60-homehook.dev; exit 1; }
  luna-send -n 1 luna://com.webos.applicationManager/closeByAppId '{\"id\":\"com.samrenfrew.lumen.native\"}' >/dev/null 2>&1 || true
  luna-send -n 1 luna://com.webos.applicationManager/closeByAppId '{\"id\":\"com.samrenfrew.lumen.native.overlay\"}' >/dev/null 2>&1 || true
  killall lumen lumen-overlay 2>/dev/null || true
  sleep 0.3 2>/dev/null || sleep 1
  cp -f /tmp/lumen.dev.bin '$NATIVE/lumen.new' && chmod +x '$NATIVE/lumen.new' && mv -f '$NATIVE/lumen.new' '$NATIVE/lumen'
  if [ -d '$OVERLAY' ]; then
    cp -f /tmp/lumen.dev.bin '$OVERLAY/lumen-overlay.new' && chmod +x '$OVERLAY/lumen-overlay.new' && mv -f '$OVERLAY/lumen-overlay.new' '$OVERLAY/lumen-overlay'
  fi
  if [ -d '$NATIVE/tv' ]; then
    cp -f /tmp/aerial.dev.html '$NATIVE/tv/aerial.html' && chmod 644 '$NATIVE/tv/aerial.html'
    cp -f /tmp/home-setup.dev.sh '$NATIVE/tv/home-setup.sh' && chmod 755 '$NATIVE/tv/home-setup.sh'
    cp -f /tmp/watch.dev.sh '$NATIVE/tv/watch.sh' && chmod 755 '$NATIVE/tv/watch.sh'
    cp -f /tmp/home.dev.sh '$NATIVE/tv/home.sh' && chmod 755 '$NATIVE/tv/home.sh'
    cp -f /tmp/gear.dev.sh '$NATIVE/tv/gear.sh' && chmod 755 '$NATIVE/tv/gear.sh'
    cp -f /tmp/shield-pointer.dev.sh '$NATIVE/tv/shield-pointer.sh' && chmod 755 '$NATIVE/tv/shield-pointer.sh'
    cp -f /tmp/shield-pointer.dev.py '$NATIVE/tv/shield-pointer.py' && chmod 755 '$NATIVE/tv/shield-pointer.py'
    cp -f /tmp/shield-uhid.dev '$NATIVE/tv/shield-uhid' && chmod 755 '$NATIVE/tv/shield-uhid'
    cp -f /tmp/60-homehook.dev '$NATIVE/tv/60-homehook' && chmod 755 '$NATIVE/tv/60-homehook'
  fi
  if [ -d /var/lib/homehook ]; then
    cp -f /tmp/aerial.dev.html /var/lib/homehook/aerial.html && chmod 644 /var/lib/homehook/aerial.html
    cp -f /tmp/home-setup.dev.sh /var/lib/homehook/home-setup.sh && chmod 755 /var/lib/homehook/home-setup.sh
    cp -f /tmp/watch.dev.sh /var/lib/homehook/watch.sh && chmod 755 /var/lib/homehook/watch.sh
    cp -f /tmp/home.dev.sh /var/lib/homehook/home.sh && chmod 755 /var/lib/homehook/home.sh
    cp -f /tmp/gear.dev.sh /var/lib/homehook/gear.sh && chmod 755 /var/lib/homehook/gear.sh
    cp -f /tmp/shield-pointer.dev.sh /var/lib/homehook/shield-pointer.sh && chmod 755 /var/lib/homehook/shield-pointer.sh
    cp -f /tmp/shield-pointer.dev.py /var/lib/homehook/shield-pointer.py && chmod 755 /var/lib/homehook/shield-pointer.py
    cp -f /tmp/shield-uhid.dev /var/lib/homehook/shield-uhid && chmod 755 /var/lib/homehook/shield-uhid
    cp -f /tmp/60-homehook.dev /var/lib/homehook/60-homehook && chmod 755 /var/lib/homehook/60-homehook
    sh /var/lib/homehook/home-setup.sh aerial-saver sync >/dev/null 2>&1 || true
    sh /var/lib/homehook/home-setup.sh guard >/dev/null 2>&1 || true
  fi
  if [ -d /var/lib/webosbrew/init.d ]; then
    cp -f /tmp/60-homehook.dev /var/lib/webosbrew/init.d/60-homehook && chmod 755 /var/lib/webosbrew/init.d/60-homehook
  fi
  if [ -x /var/lib/webosbrew/init.d/60-homehook ]; then
    /var/lib/webosbrew/init.d/60-homehook restart >/dev/null 2>&1 || true
  fi
  luna-send -n 1 luna://com.webos.applicationManager/closeByAppId '{\"id\":\"com.samrenfrew.lumen.nosignal\"}' >/dev/null 2>&1 || true
  rm -f /tmp/lumen.dev.bin /tmp/aerial.dev.html /tmp/home-setup.dev.sh /tmp/watch.dev.sh /tmp/home.dev.sh /tmp/gear.dev.sh /tmp/shield-pointer.dev.sh /tmp/shield-pointer.dev.py /tmp/shield-uhid.dev /tmp/60-homehook.dev
  luna-send -n 1 luna://com.webos.applicationManager/launch '{\"id\":\"com.samrenfrew.lumen.native\"}' >/dev/null 2>&1
"
echo "==> Live on TV!"

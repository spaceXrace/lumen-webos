#!/usr/bin/env python3
"""
LG C5 (webOS) -> NVIDIA Shield ultra-low-latency pointer & remote bridge.

Reads the auto-detected Magic Remote evdev ("LGE M-RCU - Builtin [0]") on a
rooted LG webOS TV, grabs it ONLY while the Shield HDMI input (default:
com.webos.app.hdmi3) is the sole foreground card window (overlay-aware, via
com.webos.surfacemanager/getForegroundWindowInfo), forwards pointer/scroll/
click/D-pad/Back/media over raw UDP to shield-uhid, handles Volume/Mute via
com.webos.audio Luna calls, and can remap a configurable Shield Home key
(--shield-home-key) to Consumer AC Home.

Settings are read live from /var/lib/homehook/lumen-config.json
(shieldPointerHost, shieldPointerHdmi, shieldPointerGain,
shieldPointerHomeKey) and reloaded when the file changes. If the Shield stops
answering while grabbed, the daemon runs a pure-Python + /usr/bin/openssl ADB
bootstrapper in a background child to push/start shield-uhid there.
"""

import argparse
import codecs
import errno
import fcntl
import json
import os
import select
import signal
import socket
import struct
import subprocess
import sys
import time

# ---- evdev constants (32-bit userspace on LG webOS: struct input_event = 16 bytes) ----
INPUT_EVENT_FMT = "llHHi"
INPUT_EVENT_SIZE = struct.calcsize(INPUT_EVENT_FMT)

EV_SYN = 0x00
EV_KEY = 0x01
EV_REL = 0x02
EV_ABS = 0x03

SYN_REPORT = 0
ABS_X = 0x00
ABS_Y = 0x01
REL_WHEEL = 0x08
REL_WHEEL_HI_RES = 0x0b

EVIOCGRAB = 0x40044590

# LG Magic Remote evdev keycodes -> Shield HID actions
BTN_LEFT = 272              # Magic Remote wheel click (pointer active)
KEY_ENTER = 28              # Magic Remote OK/click (mouse click when pointer active)
SYNTH_CURSOR_ACTIVE = 1198  # 0x4AE synthetic cursor-active event from lginput2
SYNTH_CURSOR_INACTIVE = 1199  # 0x4AF synthetic cursor-inactive event from lginput2
KEY_MUTE = 113
KEY_VOLUMEDOWN = 114
KEY_VOLUMEUP = 115
CONSUMER_AC_HOME = 0x0223
DPAD_KEYS = {103, 105, 106, 108}

# TV audio controls (non-blocking Luna children; never sent through /dev/uinput)
VOLUME_RATE_LIMIT = 0.06
MUTE_SCRIPT = "/var/lib/homehook/mute.sh"
FALLBACK_MUTE_SH = (
    "out=$(luna-send -n 1 -w 2000 luna://com.webos.audio/getVolume '{}' </dev/null 2>/dev/null); "
    "case \"$out\" in *'\"muted\":true'*|*'\"muteStatus\":true'*) nxt=false ;; *) nxt=true ;; esac; "
    "exec luna-send -n 1 luna://com.webos.audio/setMuted \"{\\\"muted\\\":$nxt}\" </dev/null >/dev/null 2>&1"
)

# Linux evdev key -> USB HID Keyboard usage (Report ID 2)
EVDEV_TO_HID_KEY = {
    28:  0x28,  # KEY_ENTER -> Enter (synthetic click handled separately when pointer active)
    103: 0x52,  # KEY_UP    -> Up Arrow
    108: 0x51,  # KEY_DOWN  -> Down Arrow
    105: 0x50,  # KEY_LEFT  -> Left Arrow
    106: 0x4F,  # KEY_RIGHT -> Right Arrow
}

# Linux evdev key -> USB HID Consumer Control usage (Report ID 3)
EVDEV_TO_CONSUMER = {
    412: 0x0224,  # LG Back (KEY_PREVIOUS) -> AC Back
    158: 0x0224,  # KEY_BACK               -> AC Back
    164: 0x00CD,  # KEY_PLAYPAUSE          -> Play/Pause
    207: 0x00CD,  # KEY_PLAY               -> Play/Pause
    119: 0x00CD,  # KEY_PAUSE              -> Play/Pause
    128: 0x00B7,  # KEY_STOP               -> Stop
    208: 0x00B3,  # KEY_FASTFORWARD        -> Fast Forward
    168: 0x00B4,  # KEY_REWIND             -> Rewind
    163: 0x00B5,  # KEY_NEXTSONG           -> Scan Next Track
    165: 0x00B6,  # KEY_PREVIOUSSONG       -> Scan Previous Track
}

# Pointer auto-sleep timeout matching Android cursor auto-hide / LG cursor sleep
POINTER_IDLE_TIMEOUT = 12.0

# Transient HUD overlays that must not block grabbing bare HDMI 3.
IGNORED_OVERLAY_APP_IDS = {"com.webos.app.volume"}
IGNORED_OVERLAY_WINDOW_TYPES = {
    "_WEBOS_WINDOW_TYPE_VOLUME",
    "_WEBOS_WINDOW_TYPE_TOAST",
    "_WEBOS_WINDOW_TYPE_INDICATOR",
}
ACTIVE_APP_WINDOW_TYPE = "_WEBOS_WINDOW_TYPE_CARD"
LUMEN_OVERLAY_APP_ID = "com.samrenfrew.lumen.native.overlay"
LUMEN_TOPUI_WINDOW_TYPE = "_WEBOS_WINDOW_TYPE_TOPUI"
FORCE_RELEASE_SECS = 0.8
PERIODIC_WINDOW_CHECK_SECS = 1.0
OVERLAY_RECENT_SECS = 3.0

# LG cursor recenter for borderless infinite movement.
CURSOR_CENTER_X = 960
CURSOR_CENTER_Y = 540
RECENTER_COOLDOWN = 0.10
RECENTER_SETTLE = 0.12
RECENTER_EDGE_X_LOW = 260
RECENTER_EDGE_X_HIGH = 1660
RECENTER_EDGE_Y_LOW = 200
RECENTER_EDGE_Y_HIGH = 880
JUMP_GUARD_X = 240
JUMP_GUARD_Y = 180
RECENTER_JUMP_GUARD = 120

# ---- Live config, link state, and Shield ADB bootstrap ----
CONFIG_PATH = "/var/lib/homehook/lumen-config.json"
STATE_PATH = "/tmp/shield-pointer.state"
ADB_KEY_PATH = "/var/lib/homehook/shield-adbkey"
SHIELD_BIN_PATH = "/var/lib/homehook/shield-uhid"
SHIELD_REMOTE_BIN = "/data/local/tmp/shield-uhid"
DEFAULT_SHIELD_HOST = "192.168.3.45"
DEFAULT_SHIELD_HDMI = "com.webos.app.hdmi3"
DEFAULT_SHIELD_GAIN = 0.45
DEFAULT_SHIELD_HOME_KEY = 1023
GAIN_MIN = 0.15
GAIN_MAX = 1.5
LINK_TIMEOUT = 6.0
BOOTSTRAP_INTERVAL = 30.0
STATUS_PING_INTERVAL = 2.0


def clamp_gain(value) -> float:
    try:
        v = float(value)
    except (TypeError, ValueError):
        return DEFAULT_SHIELD_GAIN
    if v != v:  # NaN
        return DEFAULT_SHIELD_GAIN
    return max(GAIN_MIN, min(GAIN_MAX, v))


def load_config(path: str = CONFIG_PATH) -> dict:
    cfg = {
        "host": DEFAULT_SHIELD_HOST,
        "app_id": DEFAULT_SHIELD_HDMI,
        "gain": DEFAULT_SHIELD_GAIN,
        "home_key": DEFAULT_SHIELD_HOME_KEY,
    }
    try:
        with open(path, "r", encoding="utf-8") as f:
            raw = json.load(f)
    except Exception:
        return cfg
    data = raw.get("config", raw) if isinstance(raw, dict) else {}
    if not isinstance(data, dict):
        return cfg
    h = data.get("shieldPointerHost")
    if isinstance(h, str) and h.strip():
        cfg["host"] = h.strip()
    a = data.get("shieldPointerHdmi")
    if isinstance(a, str) and a.strip():
        cfg["app_id"] = a.strip()
    if data.get("shieldPointerGain") is not None:
        cfg["gain"] = clamp_gain(data.get("shieldPointerGain"))
    k = data.get("shieldPointerHomeKey")
    if k is not None and not isinstance(k, bool):
        try:
            cfg["home_key"] = int(k)
        except (TypeError, ValueError):
            pass
    return cfg


def config_signature(path: str = CONFIG_PATH):
    try:
        st = os.stat(path)
        return (st.st_mtime_ns, st.st_size)
    except OSError:
        return None


def _adb_cmd_id(name: bytes) -> int:
    return struct.unpack("<I", name)[0]


ADB_CNXN = _adb_cmd_id(b"CNXN")
ADB_AUTH = _adb_cmd_id(b"AUTH")
ADB_OPEN = _adb_cmd_id(b"OPEN")
ADB_OKAY = _adb_cmd_id(b"OKAY")
ADB_CLSE = _adb_cmd_id(b"CLSE")
ADB_WRTE = _adb_cmd_id(b"WRTE")
ADB_VERSION = 0x01000000
ADB_MAX_DATA = 1024 * 1024
ADB_AUTH_TOKEN = 1
ADB_AUTH_SIGNATURE = 2
ADB_AUTH_RSAPUBLICKEY = 3


class AdbError(Exception):
    pass


def sign_adb_token(key_path: str, token: bytes) -> bytes:
    """Sign a 20-byte ADB auth token with PKCS#1 v1.5 SHA-1 via openssl."""
    if not os.path.isfile(key_path):
        raise AdbError(f"ADB key not found: {key_path}")
    try:
        proc = subprocess.run(
            ["openssl", "pkeyutl", "-sign", "-inkey", key_path, "-pkeyopt", "digest:sha1"],
            input=token,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            timeout=5,
        )
    except (OSError, subprocess.SubprocessError) as e:
        raise AdbError(f"openssl sign failed: {e}")
    if proc.returncode != 0:
        # Fallback for OpenSSL builds without pkeyutl -pkeyopt digest:sha1:
        # prepend the SHA-1 DigestInfo and sign raw with rsautl.
        prefix = bytes.fromhex("3021300906052b0e03021a05000414")
        try:
            proc = subprocess.run(
                ["openssl", "rsautl", "-sign", "-inkey", key_path],
                input=prefix + token,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=5,
            )
        except (OSError, subprocess.SubprocessError) as e:
            raise AdbError(f"openssl sign failed: {e}")
        if proc.returncode != 0:
            err = proc.stderr.decode("utf-8", "ignore").strip()
            raise AdbError(f"openssl sign failed: {err or proc.returncode}")
    return proc.stdout


def load_adb_pubkey(path: str) -> bytes:
    try:
        with open(path, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line:
                    return line.encode("ascii")
    except OSError as e:
        raise AdbError(f"ADB public key not found: {path}: {e}")
    raise AdbError(f"ADB public key is empty: {path}")


class AdbStream:
    def __init__(self, conn: "AdbConnection", local_id: int, remote_id: int):
        self.conn = conn
        self.local_id = local_id
        self.remote_id = remote_id
        self.buf = bytearray()
        self.closed = False

    def _pump(self):
        while True:
            cmd, arg0, arg1, data = self.conn._recv_packet()
            if arg1 != self.local_id:
                continue
            if cmd == b"OKAY":
                return "okay", data
            if cmd == b"WRTE":
                self.conn._send(b"OKAY", self.local_id, arg0, b"")
                self.buf += data
                return "wrte", data
            if cmd == b"CLSE":
                self.conn._send(b"CLSE", self.local_id, self.remote_id, b"")
                self.closed = True
                return "clse", data

    def write(self, data: bytes):
        if self.closed:
            raise AdbError("ADB stream closed")
        if not data:
            return
        chunk_size = max(1024, min(65536, self.conn.maxdata))
        pos = 0
        while pos < len(data):
            chunk = data[pos:pos + chunk_size]
            pos += len(chunk)
            self.conn._send(b"WRTE", self.local_id, self.remote_id, chunk)
            while True:
                ev, _ = self._pump()
                if ev == "okay":
                    break
                if ev == "clse":
                    raise AdbError("ADB stream closed during write")

    def read_exact(self, n: int) -> bytes:
        while len(self.buf) < n:
            ev, _ = self._pump()
            if ev == "clse":
                raise AdbError("ADB stream closed before enough data")
        out = bytes(self.buf[:n])
        del self.buf[:n]
        return out

    def read_all_until_close(self) -> bytes:
        out = bytearray(self.buf)
        self.buf.clear()
        while not self.closed:
            self._pump()
            if self.buf:
                out += self.buf
                self.buf.clear()
        return bytes(out)

    def close(self):
        if self.closed:
            return
        try:
            self.conn._send(b"CLSE", self.local_id, self.remote_id, b"")
            while not self.closed:
                self._pump()
        except AdbError:
            pass
        self.closed = True


class AdbConnection:
    def __init__(self, host: str, port: int = 5555, timeout: float = 6.0):
        self.host = host
        self.port = port
        self.timeout = timeout
        self.sock = None
        self.maxdata = ADB_MAX_DATA
        self._next_id = 0

    def _send(self, cmd, arg0: int, arg1: int, data: bytes = b""):
        if isinstance(cmd, bytes):
            cmd = _adb_cmd_id(cmd)
        checksum = sum(data) & 0xFFFFFFFF
        header = struct.pack("<6I", cmd, arg0, arg1, len(data), checksum, cmd ^ 0xFFFFFFFF)
        try:
            self.sock.sendall(header + data)
        except OSError as e:
            raise AdbError(f"ADB send failed: {e}")

    def _recv_exact(self, n: int) -> bytes:
        buf = bytearray()
        while len(buf) < n:
            try:
                chunk = self.sock.recv(n - len(buf))
            except socket.timeout:
                raise AdbError("ADB timeout")
            except OSError as e:
                raise AdbError(f"ADB recv failed: {e}")
            if not chunk:
                raise AdbError("ADB connection closed")
            buf += chunk
        return bytes(buf)

    def _recv_packet(self):
        hdr = self._recv_exact(24)
        cmd, arg0, arg1, length, checksum, magic = struct.unpack("<6I", hdr)
        if magic != (cmd ^ 0xFFFFFFFF):
            raise AdbError("ADB bad magic")
        if length > 16 * 1024 * 1024:
            raise AdbError(f"ADB packet too large: {length}")
        data = self._recv_exact(length) if length else b""
        if length and (sum(data) & 0xFFFFFFFF) != checksum:
            raise AdbError("ADB bad checksum")
        return struct.pack("<I", cmd), arg0, arg1, data

    def connect(self, key_path: str, pubkey_path: str = None):
        try:
            self.sock = socket.create_connection((self.host, self.port), timeout=self.timeout)
        except OSError as e:
            raise AdbError(f"connect {self.host}:{self.port}: {e}")
        self.sock.settimeout(self.timeout)
        self._send(b"CNXN", ADB_VERSION, ADB_MAX_DATA, b"host::lumen-shield-pointer\0")
        tried_sig = False
        tried_pub = False
        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline:
            cmd, arg0, arg1, data = self._recv_packet()
            if cmd == b"CNXN":
                if 0 < arg1 <= ADB_MAX_DATA:
                    self.maxdata = arg1
                return
            if cmd == b"AUTH":
                if arg0 != ADB_AUTH_TOKEN:
                    raise AdbError(f"unexpected AUTH type {arg0}")
                if not tried_sig:
                    sig = sign_adb_token(key_path, data)
                    self._send(b"AUTH", ADB_AUTH_SIGNATURE, 0, sig)
                    tried_sig = True
                elif not tried_pub:
                    pub = load_adb_pubkey(pubkey_path or (key_path + ".pub"))
                    self._send(b"AUTH", ADB_AUTH_RSAPUBLICKEY, 0, pub + b"\0")
                    tried_pub = True
                else:
                    raise AdbError("ADB authentication rejected (authorize this TV key on Shield)")
            else:
                raise AdbError(f"unexpected ADB packet {cmd!r}")
        raise AdbError("ADB authentication timed out")

    def open(self, service: bytes) -> AdbStream:
        self._next_id = (self._next_id + 1) & 0xFFFFFFFF
        if self._next_id == 0:
            self._next_id = 1
        local_id = self._next_id
        payload = service if isinstance(service, bytes) else service.encode("utf-8")
        if not payload.endswith(b"\0"):
            payload += b"\0"
        self._send(b"OPEN", local_id, 0, payload)
        while True:
            cmd, arg0, arg1, data = self._recv_packet()
            if arg1 != local_id:
                continue
            if cmd == b"OKAY":
                return AdbStream(self, local_id, arg0)
            if cmd == b"CLSE":
                raise AdbError("ADB open failed (CLSE)")

    def shell(self, command: str) -> str:
        stream = self.open(b"shell:" + command.encode("utf-8"))
        try:
            out = stream.read_all_until_close()
        finally:
            stream.close()
        return out.decode("utf-8", "replace")

    def push(self, data: bytes, remote_path: str, mode: int = 0o100755, mtime: int = None):
        stream = self.open(b"sync:")
        try:
            info = f"{remote_path},{int(mode)}".encode("utf-8")
            stream.write(struct.pack("<4sI", b"SEND", len(info)) + info)
            chunk_size = 32768
            pos = 0
            while pos < len(data):
                chunk = data[pos:pos + chunk_size]
                pos += len(chunk)
                stream.write(struct.pack("<4sI", b"DATA", len(chunk)) + chunk)
            mt = int(time.time()) if mtime is None else int(mtime)
            stream.write(struct.pack("<4sI", b"DONE", mt))
            hdr = stream.read_exact(8)
            sid, size = struct.unpack("<4sI", hdr)
            detail = stream.read_exact(size) if size else b""
            if sid == b"FAIL":
                raise AdbError(f"sync push failed: {detail.decode('utf-8', 'replace')}")
            if sid != b"OKAY":
                raise AdbError(f"sync push unexpected reply {sid!r}")
        finally:
            stream.close()

    def close(self):
        if self.sock is not None:
            try:
                self.sock.close()
            except OSError:
                pass
            self.sock = None


def udp_ping_once(host: str, port: int, timeout: float = 0.25):
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    try:
        sock.settimeout(timeout)
        seq = int(time.monotonic() * 1000) & 0xFF
        pkt = struct.pack("<2sBB", b"LP", 0x00, seq)
        t0 = time.perf_counter()
        sock.sendto(pkt, (host, port))
        while True:
            try:
                data, _addr = sock.recvfrom(64)
            except socket.timeout:
                return None
            if len(data) >= 3 and data[:2] == b"LP" and data[2] == 0x00:
                return (time.perf_counter() - t0) * 1000.0
    except OSError:
        return None
    finally:
        sock.close()


def bootstrap_shield(host: str, adb_port: int = 5555, udp_port: int = 27183,
                     binary_path: str = SHIELD_BIN_PATH, key_path: str = ADB_KEY_PATH,
                     force_adb: bool = False):
    """Ensure shield-uhid is running on the Shield. Returns (ok, message)."""
    if not host:
        return False, "no Shield host configured"
    if not force_adb:
        for _ in range(2):
            rtt = udp_ping_once(host, udp_port, 0.25)
            if rtt is not None:
                return True, f"connected ({rtt:.1f} ms)"
    if not os.path.isfile(key_path):
        return False, f"ADB key not found: {key_path}"
    if not os.path.isfile(binary_path):
        return False, f"shield-uhid binary not found: {binary_path}"
    try:
        with open(binary_path, "rb") as f:
            binary = f.read()
    except OSError as e:
        return False, f"could not read {binary_path}: {e}"

    conn = AdbConnection(host, adb_port)
    try:
        conn.connect(key_path, key_path + ".pub")
        need_push = True
        try:
            size_out = conn.shell(f"wc -c < {SHIELD_REMOTE_BIN} 2>/dev/null")
            nums = [x for x in size_out.replace("\r", " ").replace("\n", " ").split() if x.isdigit()]
            if nums and int(nums[-1]) == len(binary):
                need_push = False
        except AdbError:
            need_push = True
        if need_push:
            conn.push(binary, SHIELD_REMOTE_BIN, mode=0o100755)
        conn.shell(f"chmod 755 {SHIELD_REMOTE_BIN} && {SHIELD_REMOTE_BIN} -d")
    except AdbError as e:
        return False, str(e)
    except Exception as e:
        return False, f"{type(e).__name__}: {e}"
    finally:
        conn.close()

    time.sleep(0.4)
    for _ in range(6):
        rtt = udp_ping_once(host, udp_port, 0.25)
        if rtt is not None:
            return True, f"connected via ADB ({rtt:.1f} ms)"
        time.sleep(0.1)
    return False, "shield-uhid started but UDP PING got no reply"


def read_abs_value(fd: int, axis: int):
    """Read current ABS axis value from evdev via EVIOCGABS (~10 us)."""
    req = (2 << 30) | (24 << 16) | (0x45 << 8) | (0x40 + axis)
    buf = bytearray(24)
    try:
        fcntl.ioctl(fd, req, buf, True)
        return struct.unpack_from("i", buf, 0)[0]
    except OSError:
        return None


class ShieldClient:
    def __init__(self, host: str, port: int):
        self.addr = (host, port)
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.setblocking(False)
        self.seq = 0
        self.last_tx = 0.0

    def _next_seq(self) -> int:
        self.seq = (self.seq + 1) & 0xFF
        return self.seq

    def _send(self, pkt: bytes):
        try:
            self.sock.sendto(pkt, self.addr)
            self.last_tx = time.monotonic()
        except OSError:
            pass

    def send_ping(self):
        pkt = struct.pack("<2sBB", b"LP", 0x00, self._next_seq())
        self._send(pkt)

    def send_mouse(self, buttons: int, dx: int, dy: int, wheel: int):
        dx = max(-32767, min(32767, dx))
        dy = max(-32767, min(32767, dy))
        wheel = max(-127, min(127, wheel))
        pkt = struct.pack("<2sBBBhhb", b"LP", 0x01, self._next_seq(), buttons & 0x07, dx, dy, wheel)
        self._send(pkt)

    def send_keys(self, hid_keys: list):
        keys = (hid_keys[:6] + [0] * 6)[:6]
        pkt = struct.pack("<2sBBB6B", b"LP", 0x02, self._next_seq(), 0, *keys)
        self._send(pkt)

    def send_consumer(self, usage: int):
        pkt = struct.pack("<2sBBH", b"LP", 0x03, self._next_seq(), usage & 0xFFFF)
        self._send(pkt)

    def drain_rx(self) -> bool:
        got_pong = False
        while True:
            try:
                data, _ = self.sock.recvfrom(64)
            except OSError:
                break
            if len(data) >= 3 and data[:3] == b"LP\x00":
                got_pong = True
        return got_pong


def find_mrcu_device(preferred: str) -> str:
    if preferred:
        return preferred
    try:
        with open("/proc/bus/input/devices", "r", encoding="utf-8", errors="ignore") as f:
            block = ""
            for line in f:
                if line.strip() == "":
                    if 'Name="LGE M-RCU - Builtin [0]"' in block:
                        for b in block.splitlines():
                            if b.startswith("H: Handlers="):
                                for tok in b.split():
                                    if tok.startswith("event"):
                                        return f"/dev/input/{tok}"
                    block = ""
                else:
                    block += line
            if 'Name="LGE M-RCU - Builtin [0]"' in block:
                for b in block.splitlines():
                    if b.startswith("H: Handlers="):
                        for tok in b.split():
                            if tok.startswith("event"):
                                return f"/dev/input/{tok}"
    except OSError:
        pass
    return ""


def start_luna_window_watcher():
    master_fd, slave_fd = os.openpty()
    try:
        proc = subprocess.Popen(
            [
                "luna-send",
                "-i",
                "luna://com.webos.surfacemanager/getForegroundWindowInfo",
                '{"subscribe":true}',
            ],
            stdin=subprocess.DEVNULL,
            stdout=slave_fd,
            stderr=subprocess.DEVNULL,
            close_fds=True,
        )
    except Exception:
        os.close(master_fd)
        os.close(slave_fd)
        raise
    os.close(slave_fd)
    return proc, master_fd


def filter_overlay_windows(windows: list) -> list:
    filtered = []
    for w in windows:
        if not isinstance(w, dict):
            continue
        if w.get("appId") in IGNORED_OVERLAY_APP_IDS:
            continue
        if w.get("windowType") in IGNORED_OVERLAY_WINDOW_TYPES:
            continue
        # Lumen's TOPUI banner/switch pill has no input region and must never
        # release the Shield grab; real OVERLAY surfaces (Dock/Quick/Guide)
        # stay unignored so they release Shield at once.
        if (
            w.get("appId") == LUMEN_OVERLAY_APP_ID
            and w.get("windowType") == LUMEN_TOPUI_WINDOW_TYPE
        ):
            continue
        filtered.append(w)
    return filtered


def windows_want_grab(windows: list, app_id: str) -> tuple:
    filtered = filter_overlay_windows(windows)
    if len(filtered) != 1:
        return filtered, False
    w = filtered[0]
    want = (w.get("appId") == app_id and w.get("windowType") == ACTIVE_APP_WINDOW_TYPE)
    return filtered, want


def main():
    ap = argparse.ArgumentParser(description="LG C5 Magic Remote -> NVIDIA Shield UHID UDP bridge")
    ap.add_argument("--host", default=None, help=f"Shield IP address (default: shieldPointerHost or {DEFAULT_SHIELD_HOST})")
    ap.add_argument("--port", type=int, default=27183, help="Shield UDP port")
    ap.add_argument("--device", default="", help="Magic Remote evdev path (default: auto-detect LGE M-RCU)")
    ap.add_argument("--app-id", default=None, help=f"Foreground webOS appId that activates bridge (default: shieldPointerHdmi or {DEFAULT_SHIELD_HDMI})")
    ap.add_argument("--always", action="store_true", help="Always stay grabbed regardless of foreground app")
    ap.add_argument("--gain", type=float, default=None, help=f"Pointer sensitivity multiplier (default: shieldPointerGain or {DEFAULT_SHIELD_GAIN}, clamped {GAIN_MIN}..{GAIN_MAX})")
    ap.add_argument("--wheel-gain", type=int, default=1, help="Scroll wheel multiplier")
    ap.add_argument("--wake-gap", type=float, default=0.25, help="Seconds of stillness before re-anchoring ABS_X/Y")
    ap.add_argument("--keepalive", type=float, default=0.15, help="Seconds between Wi-Fi keepalive pings while grabbed")
    ap.add_argument("--keepalive-idle", type=float, default=0.0, help="Seconds of inactivity before stopping keepalive pings (0 = always keep awake while grabbed)")
    ap.add_argument("--shield-home-key", type=int, default=None, help=f"Evdev keycode to remap to Shield Consumer AC Home (default: shieldPointerHomeKey or {DEFAULT_SHIELD_HOME_KEY}; 0 = disabled)")
    ap.add_argument("--bootstrap-only", action="store_true", help="Run the Shield ADB bootstrap check/start and exit")
    ap.add_argument("--force-adb", action="store_true", help="Skip the UDP fast path during --bootstrap-only (for testing ADB)")
    ap.add_argument("--verbose", action="store_true", help="Log state transitions and events")
    args = ap.parse_args()

    cfg = load_config()
    cli_host = args.host
    cli_app = args.app_id
    cli_gain = args.gain
    cli_home_key = args.shield_home_key
    host = cli_host if cli_host is not None else cfg["host"]
    app_id = cli_app if cli_app is not None else cfg["app_id"]
    gain = clamp_gain(cli_gain) if cli_gain is not None else cfg["gain"]
    shield_home_key = cli_home_key if cli_home_key is not None else cfg["home_key"]

    if args.bootstrap_only:
        ok, msg = bootstrap_shield(host, force_adb=args.force_adb)
        if ok:
            print(f"Shield {msg}", flush=True)
            sys.exit(0)
        print(f"Shield ADB failed: {msg}", flush=True)
        sys.exit(1)

    dev_path = find_mrcu_device(args.device)
    ev_fd = None
    if dev_path:
        try:
            ev_fd = os.open(dev_path, os.O_RDONLY | os.O_NONBLOCK)
        except OSError as e:
            print(f"[bridge] failed to open {dev_path}: {e}; will keep retrying", file=sys.stderr, flush=True)
    else:
        print("[bridge] LGE M-RCU device not found yet; will keep retrying", file=sys.stderr, flush=True)
    next_reopen_t = time.monotonic() + (0.0 if ev_fd is not None else 0.25)

    shield = ShieldClient(host, args.port)
    port = args.port

    luna_proc = None
    luna_fd = None
    luna_buf = ""
    luna_decoder = json.JSONDecoder()
    luna_text_decoder = codecs.getincrementaldecoder("utf-8")(errors="ignore")

    def launch_luna_watcher():
        nonlocal luna_proc, luna_fd, luna_buf, luna_text_decoder
        luna_proc, luna_fd = start_luna_window_watcher()
        fl = fcntl.fcntl(luna_fd, fcntl.F_GETFL)
        fcntl.fcntl(luna_fd, fcntl.F_SETFL, fl | os.O_NONBLOCK)
        luna_buf = ""
        luna_text_decoder = codecs.getincrementaldecoder("utf-8")(errors="ignore")

    if not args.always:
        launch_luna_watcher()

    def close_luna_watcher():
        nonlocal luna_proc, luna_fd
        if luna_proc is not None:
            try:
                luna_proc.terminate()
                luna_proc.wait(timeout=1)
            except Exception:
                try:
                    luna_proc.kill()
                    luna_proc.wait(timeout=1)
                except Exception:
                    pass
            luna_proc = None
        if luna_fd is not None:
            try:
                os.close(luna_fd)
            except OSError:
                pass
            luna_fd = None

    def restart_luna_watcher():
        close_luna_watcher()
        launch_luna_watcher()

    running = True
    grabbed = False
    want_grab = bool(args.always)

    # Instant SIGUSR1 release (home.sh / gear.sh) and periodic fallback window poll
    force_release_until = 0.0
    force_was_active = False
    expiry_check_pending = False
    periodic_window_due = False
    wake_r, wake_w = os.pipe()
    for _fd in (wake_r, wake_w):
        _fl = fcntl.fcntl(_fd, fcntl.F_GETFL)
        fcntl.fcntl(_fd, fcntl.F_SETFL, _fl | os.O_NONBLOCK)

    # Pointer & input state
    last_x = None
    last_y = None
    last_abs_t = 0.0
    pending_x = None
    pending_y = None
    pending_wheel = 0
    wheel_hires_acc = 0
    saw_rel_wheel_this_frame = False
    acc_x = 0.0
    acc_y = 0.0
    mouse_buttons = 0
    buttons_dirty = False
    pressed_hid_keys = []
    enter_as_mouse = False
    pointer_active = False
    last_pointer_t = 0.0
    last_remote_activity_t = 0.0

    # Recenter state (non-blocking single in-flight luna-send)
    recenter_proc = None
    last_recenter_t = 0.0
    recenter_until = 0.0
    last_volume_t = 0.0
    bg_procs = []

    # Link/config/bootstrap state
    link_state = None
    last_pong_t = time.monotonic()
    last_bootstrap_t = -1e9
    bootstrap_proc = None
    cfg_sig = config_signature()
    last_cfg_check_t = time.monotonic()
    last_windows = None
    lumen_overlay_seen_at = -1e9
    last_periodic_window_t = -1e9
    periodic_proc = None
    periodic_fd = None
    periodic_buf = b""
    periodic_started_at = 0.0

    def set_link_state(state: str):
        nonlocal link_state
        if state == link_state:
            return
        link_state = state
        try:
            tmp = STATE_PATH + ".tmp"
            with open(tmp, "w", encoding="utf-8") as f:
                f.write(state + "\n")
            os.replace(tmp, STATE_PATH)
        except OSError:
            pass

    def release_all_on_shield():
        nonlocal mouse_buttons, buttons_dirty, pressed_hid_keys, enter_as_mouse
        mouse_buttons = 0
        buttons_dirty = False
        pressed_hid_keys = []
        enter_as_mouse = False
        shield.send_mouse(0, 0, 0, 0)
        shield.send_keys([])
        shield.send_consumer(0)

    def reset_motion_state():
        nonlocal last_x, last_y, last_abs_t, pending_x, pending_y, pending_wheel
        nonlocal wheel_hires_acc, saw_rel_wheel_this_frame
        nonlocal acc_x, acc_y, pointer_active, last_pointer_t
        last_x = None
        last_y = None
        last_abs_t = 0.0
        pending_x = None
        pending_y = None
        pending_wheel = 0
        wheel_hires_acc = 0
        saw_rel_wheel_this_frame = False
        acc_x = 0.0
        acc_y = 0.0
        pointer_active = False
        last_pointer_t = 0.0

    def wake_shield_cursor(now: float):
        nonlocal pointer_active, last_pointer_t
        pointer_active = True
        last_pointer_t = now
        # Single +1 px nudge (no immediate cancellation so Shield InputReader never coalesces it to 0)
        shield.send_mouse(mouse_buttons, 1, 0, 0)

    def spawn_bg(argv: list, label: str = ""):
        nonlocal bootstrap_proc
        try:
            proc = subprocess.Popen(
                argv,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            bg_procs.append(proc)
            if args.verbose and label:
                print(f"[bridge] {label}", flush=True)
            return proc
        except OSError as e:
            print(f"[bridge] failed to spawn {argv[0]}: {e}", file=sys.stderr, flush=True)
            return None

    def reap_bg():
        nonlocal bootstrap_proc
        if bg_procs:
            alive = []
            for p in bg_procs:
                if p.poll() is None:
                    alive.append(p)
                elif p is bootstrap_proc:
                    bootstrap_proc = None
            bg_procs[:] = alive

    def reap_recenter():
        nonlocal recenter_proc
        if recenter_proc is not None and recenter_proc.poll() is not None:
            recenter_proc = None

    def trigger_recenter(now: float, force: bool = False) -> bool:
        nonlocal recenter_proc, last_recenter_t, recenter_until
        reap_recenter()
        if recenter_proc is not None:
            return False
        if not force and (now - last_recenter_t) < RECENTER_COOLDOWN:
            return False
        try:
            recenter_proc = subprocess.Popen(
                [
                    "luna-send",
                    "-n",
                    "1",
                    "luna://com.webos.service.mrcu/cursor/setPosition",
                    json.dumps({"posX": CURSOR_CENTER_X, "posY": CURSOR_CENTER_Y}),
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        except OSError as e:
            print(f"[bridge] recenter luna-send failed to start: {e}", file=sys.stderr, flush=True)
            recenter_proc = None
            return False
        last_recenter_t = now
        recenter_until = now + RECENTER_SETTLE
        if args.verbose:
            print(f"[bridge] recenter LG cursor -> ({CURSOR_CENTER_X},{CURSOR_CENTER_Y})", flush=True)
        return True

    def recover_evdev(reason: str, now: float):
        nonlocal ev_fd, grabbed, next_reopen_t
        print(f"[bridge] evdev lost ({reason}); reopening in 0.25s ...", file=sys.stderr, flush=True)
        if ev_fd is not None:
            if grabbed:
                try:
                    fcntl.ioctl(ev_fd, EVIOCGRAB, 0)
                except OSError:
                    pass
            try:
                os.close(ev_fd)
            except OSError:
                pass
        ev_fd = None
        grabbed = False
        reset_motion_state()
        release_all_on_shield()
        next_reopen_t = now + 0.25

    def set_grab(enable: bool, now: float = None):
        nonlocal grabbed, last_remote_activity_t, pointer_active, last_pointer_t
        if enable == grabbed or ev_fd is None:
            return
        if now is None:
            now = time.monotonic()
        try:
            fcntl.ioctl(ev_fd, EVIOCGRAB, 1 if enable else 0)
        except OSError as e:
            if e.errno in (errno.ENODEV, errno.EIO, errno.EBADF):
                recover_evdev(f"EVIOCGRAB({int(enable)}) {e}", now)
            else:
                print(f"[bridge] EVIOCGRAB({enable}) failed: {e}", file=sys.stderr, flush=True)
            return
        grabbed = enable
        print(f"[bridge] {'GRABBED -> Shield' if grabbed else 'RELEASED -> webOS'} ({dev_path})", flush=True)
        reset_motion_state()
        if grabbed:
            last_remote_activity_t = now
            # Instant resume: PING + single cursor wake nudge (no -1 cancellation)
            pointer_active = True
            last_pointer_t = now
            shield.send_ping()
            shield.send_mouse(0, 1, 0, 0)
            # Only recenter LG cursor if it sits near an edge (skip 120 ms settle on normal switches)
            x = read_abs_value(ev_fd, ABS_X)
            y = read_abs_value(ev_fd, ABS_Y)
            if x is None or y is None or x < 300 or x > 1620 or y < 240 or y > 840:
                trigger_recenter(now, force=True)
        else:
            release_all_on_shield()

    def try_reopen_evdev(now: float):
        nonlocal ev_fd, dev_path, next_reopen_t
        if ev_fd is not None or now < next_reopen_t:
            return
        path = find_mrcu_device(args.device)
        if not path:
            next_reopen_t = now + 0.25
            return
        try:
            fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK)
        except OSError:
            next_reopen_t = now + 0.25
            return
        ev_fd = fd
        dev_path = path
        print(f"[bridge] evdev reopened: {dev_path}", flush=True)
        if want_grab and now >= force_release_until:
            set_grab(True, now)
        else:
            next_reopen_t = now + 0.25

    def apply_grab_state(now: float):
        want = want_grab and not expiry_check_pending and now >= force_release_until
        if ev_fd is not None and want != grabbed:
            set_grab(want, now)

    def apply_windows(windows: list, now: float):
        nonlocal last_windows, want_grab, lumen_overlay_seen_at
        last_windows = windows
        if any(isinstance(w, dict) and w.get("appId") == LUMEN_OVERLAY_APP_ID for w in windows):
            lumen_overlay_seen_at = now
        filtered, want = windows_want_grab(windows, app_id)
        if args.verbose:
            desc = [f"{w.get('appId')}:{w.get('windowType')}" for w in filtered]
            print(f"[bridge] windows={desc} -> grab={want}", flush=True)
        want_grab = want
        apply_grab_state(now)

    def finish_periodic_window_check():
        nonlocal periodic_proc, periodic_fd, periodic_buf
        if periodic_proc is not None:
            try:
                periodic_proc.kill()
            except Exception:
                pass
            try:
                periodic_proc.wait(timeout=0.2)
            except Exception:
                pass
            try:
                if periodic_proc.stdout is not None:
                    periodic_proc.stdout.close()
            except Exception:
                pass
        if periodic_fd is not None:
            try:
                os.close(periodic_fd)
            except OSError:
                pass
        periodic_proc = None
        periodic_fd = None
        periodic_buf = b""

    def start_periodic_window_check(now: float) -> bool:
        nonlocal periodic_proc, periodic_fd, periodic_buf, periodic_started_at, last_periodic_window_t
        if periodic_proc is not None:
            return False
        try:
            proc = subprocess.Popen(
                [
                    "luna-send",
                    "-n",
                    "1",
                    "-w",
                    "1000",
                    "luna://com.webos.surfacemanager/getForegroundWindowInfo",
                    "{}",
                ],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                bufsize=0,
            )
        except OSError:
            return False
        periodic_proc = proc
        periodic_fd = proc.stdout.fileno()
        fl = fcntl.fcntl(periodic_fd, fcntl.F_GETFL)
        fcntl.fcntl(periodic_fd, fcntl.F_SETFL, fl | os.O_NONBLOCK)
        periodic_buf = b""
        periodic_started_at = now
        last_periodic_window_t = now
        return True

    def handle_periodic_window_data(chunk, now: float):
        nonlocal periodic_buf, expiry_check_pending
        if chunk:
            periodic_buf += chunk
        if periodic_buf:
            try:
                text = periodic_buf.decode("utf-8", "ignore").lstrip()
                msg, _end = luna_decoder.raw_decode(text)
            except (json.JSONDecodeError, UnicodeDecodeError):
                msg = None
            if isinstance(msg, dict) and isinstance(msg.get("windows"), list):
                expiry_check_pending = False
                apply_windows(msg["windows"], now)
                finish_periodic_window_check()
                return
        if chunk == b"":
            finish_periodic_window_check()
            if expiry_check_pending:
                expiry_check_pending = False
                apply_grab_state(now)

    def handle_sig(signum, _frame):
        nonlocal running
        running = False

    def handle_usr1(_signum, _frame):
        nonlocal force_release_until
        force_release_until = time.monotonic() + FORCE_RELEASE_SECS
        try:
            os.write(wake_w, b"x")
        except OSError:
            pass

    signal.signal(signal.SIGINT, handle_sig)
    signal.signal(signal.SIGTERM, handle_sig)
    signal.signal(signal.SIGUSR1, handle_usr1)

    if args.always and ev_fd is not None:
        set_grab(True, time.monotonic())

    print(
        f"[bridge] ready: dev={dev_path} -> {host}:{port} "
        f"(app={app_id if not args.always else 'ALWAYS'}, gain={gain})",
        flush=True,
    )
    set_link_state("down")
    shield.send_ping()

    try:
        while running:
            now = time.monotonic()
            reap_recenter()
            reap_bg()

            if force_was_active and now >= force_release_until:
                periodic_window_due = True
                expiry_check_pending = True
            force_was_active = now < force_release_until
            if periodic_proc is not None and (now - periodic_started_at) > 2.0:
                finish_periodic_window_check()
                expiry_check_pending = False
                apply_grab_state(now)

            if not args.always and now >= force_release_until and periodic_proc is None:
                if periodic_window_due:
                    if start_periodic_window_check(now):
                        periodic_window_due = False
                        expiry_check_pending = True
                    else:
                        periodic_window_due = False
                        expiry_check_pending = False
                        apply_grab_state(now)
                elif (
                    (now - last_periodic_window_t) >= PERIODIC_WINDOW_CHECK_SECS
                    and ((now - lumen_overlay_seen_at) < OVERLAY_RECENT_SECS or grabbed)
                ):
                    start_periodic_window_check(now)

            # 0. Live config reload (~1 s mtime check)
            if now - last_cfg_check_t >= 1.0:
                last_cfg_check_t = now
                sig = config_signature()
                if sig != cfg_sig:
                    cfg_sig = sig
                    new_cfg = load_config()
                    if not cli_host and new_cfg["host"] != host:
                        host = new_cfg["host"]
                        shield.addr = (host, port)
                        last_pong_t = now - LINK_TIMEOUT
                        set_link_state("down")
                        print(f"[bridge] config: host -> {host}", flush=True)
                    if not cli_gain and new_cfg["gain"] != gain:
                        gain = new_cfg["gain"]
                        print(f"[bridge] config: gain -> {gain}", flush=True)
                    if not cli_home_key and new_cfg["home_key"] != shield_home_key:
                        shield_home_key = new_cfg["home_key"]
                        print(f"[bridge] config: home key -> {shield_home_key}", flush=True)
                    if not cli_app and new_cfg["app_id"] != app_id:
                        app_id = new_cfg["app_id"]
                        if not args.always:
                            last_windows = last_windows if last_windows is not None else []
                            _, want = windows_want_grab(last_windows, app_id)
                            want_grab = want
                            apply_grab_state(now)
                        print(f"[bridge] config: app_id -> {app_id}", flush=True)

            if ev_fd is None:
                try_reopen_evdev(now)

            rlist = [shield.sock.fileno(), wake_r]
            if ev_fd is not None:
                rlist.append(ev_fd)
            if luna_fd is not None:
                rlist.append(luna_fd)
            if periodic_fd is not None:
                rlist.append(periodic_fd)
            if grabbed:
                if args.keepalive_idle <= 0.0 or (now - last_remote_activity_t) < args.keepalive_idle:
                    timeout = args.keepalive
                else:
                    timeout = 1.0
            else:
                timeout = 0.5
            if ev_fd is None:
                timeout = min(timeout, max(0.0, next_reopen_t - time.monotonic()))
            if now < force_release_until:
                timeout = min(timeout, max(0.0, force_release_until - now))
            try:
                readable, _, _ = select.select(rlist, [], [], timeout)
            except (OSError, ValueError) as e:
                if ev_fd is not None:
                    recover_evdev(f"select {e}", time.monotonic())
                    continue
                time.sleep(0.05)
                continue

            now = time.monotonic()
            if force_was_active and now >= force_release_until:
                periodic_window_due = True
                expiry_check_pending = True
            force_was_active = now < force_release_until

            if wake_r in readable:
                try:
                    while os.read(wake_r, 64):
                        pass
                except (BlockingIOError, OSError):
                    pass
                apply_grab_state(now)

            # 1. Foreground window updates from Luna (overlay-aware)
            if luna_fd is not None and luna_fd in readable:
                try:
                    chunk = os.read(luna_fd, 4096)
                except BlockingIOError:
                    chunk = None
                except OSError:
                    chunk = b""
                if chunk == b"":
                    # luna-send died; restart watcher
                    restart_luna_watcher()
                elif chunk:
                    luna_buf += luna_text_decoder.decode(chunk)
                    while True:
                        luna_buf = luna_buf.lstrip()
                        if not luna_buf:
                            break
                        try:
                            msg, end_idx = luna_decoder.raw_decode(luna_buf)
                        except json.JSONDecodeError:
                            break
                        luna_buf = luna_buf[end_idx:]
                        if not isinstance(msg, dict):
                            continue
                        windows = msg.get("windows")
                        if not isinstance(windows, list):
                            continue
                        apply_windows(windows, now)

            if periodic_fd is not None and periodic_fd in readable:
                try:
                    chunk = os.read(periodic_fd, 4096)
                except BlockingIOError:
                    chunk = None
                except OSError:
                    chunk = b""
                handle_periodic_window_data(chunk, now)

            # 2. Drain UDP echo replies
            if shield.sock.fileno() in readable:
                if shield.drain_rx():
                    last_pong_t = now
                    set_link_state("ok")

            # 3. Read Magic Remote evdev events
            if ev_fd is not None and ev_fd in readable:
                ev_error = None
                while True:
                    try:
                        raw = os.read(ev_fd, INPUT_EVENT_SIZE * 64)
                    except BlockingIOError:
                        break
                    except OSError as e:
                        ev_error = e
                        break
                    if not raw:
                        break
                    if not grabbed:
                        # Drain silently when webOS owns the remote
                        continue

                    last_remote_activity_t = now

                    for off in range(0, len(raw) - (len(raw) % INPUT_EVENT_SIZE), INPUT_EVENT_SIZE):
                        _sec, _usec, ev_type, code, value = struct.unpack_from(INPUT_EVENT_FMT, raw, off)

                        if ev_type == EV_ABS:
                            if code == ABS_X:
                                pending_x = value
                            elif code == ABS_Y:
                                pending_y = value
                        elif ev_type == EV_REL:
                            if code == REL_WHEEL and value != 0:
                                was_asleep = (not pointer_active) or ((now - last_pointer_t) > POINTER_IDLE_TIMEOUT)
                                if was_asleep:
                                    wake_shield_cursor(now)
                                else:
                                    pointer_active = True
                                    last_pointer_t = now
                                pending_wheel += value * args.wheel_gain
                                saw_rel_wheel_this_frame = True
                            elif code == REL_WHEEL_HI_RES and value != 0:
                                if not saw_rel_wheel_this_frame:
                                    was_asleep = (not pointer_active) or ((now - last_pointer_t) > POINTER_IDLE_TIMEOUT)
                                    if was_asleep:
                                        wake_shield_cursor(now)
                                    else:
                                        pointer_active = True
                                        last_pointer_t = now
                                    wheel_hires_acc += value
                                    ticks = int(wheel_hires_acc / 120)
                                    if ticks != 0:
                                        wheel_hires_acc -= ticks * 120
                                        pending_wheel += ticks * args.wheel_gain
                        elif ev_type == EV_KEY:
                            if code == SYNTH_CURSOR_ACTIVE:
                                if value == 1:
                                    if (not pointer_active) or ((now - last_pointer_t) > POINTER_IDLE_TIMEOUT):
                                        wake_shield_cursor(now)
                                    else:
                                        pointer_active = True
                                        last_pointer_t = now
                            elif code == SYNTH_CURSOR_INACTIVE:
                                if value == 1:
                                    pointer_active = False
                            elif code == KEY_ENTER:
                                if value == 1:
                                    if pointer_active and (now - last_pointer_t) < 15.0:
                                        mouse_buttons |= 0x01
                                        buttons_dirty = True
                                        enter_as_mouse = True
                                        # Flush click immediately (SYN follows in same report)
                                        shield.send_mouse(mouse_buttons, 0, 0, 0)
                                        buttons_dirty = False
                                    else:
                                        enter_as_mouse = False
                                        if 0x28 not in pressed_hid_keys:
                                            pressed_hid_keys.append(0x28)
                                            shield.send_keys(pressed_hid_keys)
                                elif value == 0:
                                    if enter_as_mouse:
                                        mouse_buttons &= ~0x01
                                        buttons_dirty = True
                                        enter_as_mouse = False
                                        shield.send_mouse(mouse_buttons, 0, 0, 0)
                                        buttons_dirty = False
                                    else:
                                        if 0x28 in pressed_hid_keys:
                                            pressed_hid_keys.remove(0x28)
                                            shield.send_keys(pressed_hid_keys)
                            elif code == BTN_LEFT:
                                if value == 1:
                                    mouse_buttons |= 0x01
                                    buttons_dirty = True
                                elif value == 0:
                                    mouse_buttons &= ~0x01
                                    buttons_dirty = True
                            elif code in (KEY_VOLUMEUP, KEY_VOLUMEDOWN):
                                if value in (1, 2) and (now - last_volume_t) >= VOLUME_RATE_LIMIT:
                                    last_volume_t = now
                                    uri = "volumeUp" if code == KEY_VOLUMEUP else "volumeDown"
                                    spawn_bg(
                                        ["luna-send", "-n", "1", f"luna://com.webos.audio/{uri}", "{}"],
                                        f"TV {uri} (val={value})",
                                    )
                            elif code == KEY_MUTE:
                                if value == 1:
                                    argv = (
                                        ["sh", MUTE_SCRIPT]
                                        if os.path.isfile(MUTE_SCRIPT)
                                        else ["sh", "-c", FALLBACK_MUTE_SH]
                                    )
                                    spawn_bg(argv, "TV mute toggle")
                            elif shield_home_key and code == shield_home_key:
                                if value == 1:
                                    shield.send_consumer(CONSUMER_AC_HOME)
                                elif value == 0:
                                    shield.send_consumer(0)
                            elif code in EVDEV_TO_HID_KEY:
                                if code in DPAD_KEYS and value == 1:
                                    pointer_active = False
                                hid = EVDEV_TO_HID_KEY[code]
                                if value == 1:
                                    if hid not in pressed_hid_keys:
                                        pressed_hid_keys.append(hid)
                                        shield.send_keys(pressed_hid_keys)
                                elif value == 0:
                                    if hid in pressed_hid_keys:
                                        pressed_hid_keys.remove(hid)
                                        shield.send_keys(pressed_hid_keys)
                            elif code in EVDEV_TO_CONSUMER:
                                if value == 1:
                                    shield.send_consumer(EVDEV_TO_CONSUMER[code])
                                elif value == 0:
                                    shield.send_consumer(0)
                            elif args.verbose and value != 2:
                                print(f"[bridge] unhandled key code={code} val={value}", flush=True)
                        elif ev_type == EV_SYN and code == SYN_REPORT:
                            dx = 0
                            dy = 0
                            if pending_x is not None or pending_y is not None:
                                nx = pending_x if pending_x is not None else last_x
                                ny = pending_y if pending_y is not None else last_y
                                pending_x = None
                                pending_y = None
                                if nx is not None and ny is not None:
                                    if last_x is None or last_y is None or (now - last_abs_t) > args.wake_gap:
                                        # Re-anchor smoothly after cursor sleep/wake jump
                                        was_asleep = (not pointer_active) or ((now - last_pointer_t) > POINTER_IDLE_TIMEOUT)
                                        last_x, last_y = nx, ny
                                        acc_x = 0.0
                                        acc_y = 0.0
                                        pointer_active = True
                                        last_pointer_t = now
                                        if grabbed and was_asleep:
                                            # Make Shield cursor appear on this very frame
                                            shield.send_mouse(mouse_buttons, 1, 0, 0)
                                    else:
                                        raw_dx = nx - last_x
                                        raw_dy = ny - last_y
                                        recenter_jump = (
                                            now < recenter_until
                                            and abs(nx - CURSOR_CENTER_X) < 80
                                            and abs(ny - CURSOR_CENTER_Y) < 80
                                            and (abs(raw_dx) > RECENTER_JUMP_GUARD or abs(raw_dy) > RECENTER_JUMP_GUARD)
                                        )
                                        if (
                                            abs(raw_dx) > JUMP_GUARD_X
                                            or abs(raw_dy) > JUMP_GUARD_Y
                                            or recenter_jump
                                        ):
                                            # Teleport/recenter spike: re-anchor silently
                                            last_x, last_y = nx, ny
                                            acc_x = 0.0
                                            acc_y = 0.0
                                        else:
                                            acc_x += raw_dx * gain
                                            acc_y += raw_dy * gain
                                            dx = int(acc_x)
                                            dy = int(acc_y)
                                            acc_x -= dx
                                            acc_y -= dy
                                            last_x, last_y = nx, ny
                                            if raw_dx != 0 or raw_dy != 0:
                                                pointer_active = True
                                                last_pointer_t = now
                                    last_abs_t = now
                                    if grabbed and (
                                        nx < RECENTER_EDGE_X_LOW
                                        or nx > RECENTER_EDGE_X_HIGH
                                        or ny < RECENTER_EDGE_Y_LOW
                                        or ny > RECENTER_EDGE_Y_HIGH
                                    ):
                                        trigger_recenter(now)

                            if dx != 0 or dy != 0 or pending_wheel != 0 or buttons_dirty:
                                shield.send_mouse(mouse_buttons, dx, dy, pending_wheel)
                                pending_wheel = 0
                                buttons_dirty = False
                            saw_rel_wheel_this_frame = False

                if ev_error is not None:
                    recover_evdev(f"read {ev_error}", now)
                    continue

            # 4. Keep Shield Wi-Fi awake at ~1ms RTT continuously while grabbed
            # (unless a positive --keepalive-idle cutoff was requested)
            if grabbed and (
                args.keepalive_idle <= 0.0
                or (now - last_remote_activity_t) < args.keepalive_idle
            ):
                if (now - shield.last_tx) >= args.keepalive:
                    shield.send_ping()

            # 5. Link state, light status probes while ungrabbed, and ADB auto-bootstrap
            if (now - last_pong_t) > LINK_TIMEOUT:
                set_link_state("down")
            if not grabbed:
                if (now - shield.last_tx) >= STATUS_PING_INTERVAL:
                    shield.send_ping()
            elif (now - last_pong_t) > LINK_TIMEOUT and (now - last_bootstrap_t) >= BOOTSTRAP_INTERVAL:
                if os.path.isfile(ADB_KEY_PATH) and (bootstrap_proc is None or bootstrap_proc.poll() is not None):
                    argv = ["python3", "/var/lib/homehook/shield-pointer.py", "--bootstrap-only"]
                    if cli_host is not None:
                        argv += ["--host", host]
                    bootstrap_proc = spawn_bg(argv, "Shield ADB bootstrap")
                    last_bootstrap_t = now

    finally:
        set_grab(False)
        for proc in [recenter_proc] + bg_procs:
            if proc is not None:
                try:
                    proc.terminate()
                    proc.wait(timeout=1)
                except Exception:
                    try:
                        proc.kill()
                    except Exception:
                        pass
        if ev_fd is not None:
            try:
                os.close(ev_fd)
            except OSError:
                pass
        close_luna_watcher()
        finish_periodic_window_check()
        for fd in (wake_r, wake_w):
            try:
                os.close(fd)
            except OSError:
                pass
        print("[bridge] stopped cleanly", flush=True)


if __name__ == "__main__":
    main()

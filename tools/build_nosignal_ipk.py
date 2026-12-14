#!/usr/bin/env python3
"""Builds a minimal webOS .ipk for com.samrenfrew.lumen.nosignal (a hidden card web app
that plays Aerial flyovers when an HDMI input has no signal, avoiding HDMI's refusal of
screenSaver windows and hardware video plane conflicts)."""
import io, json, os, sys, tarfile

APP_ID = "com.samrenfrew.lumen.nosignal"
VERSION = "1.0.0"

def ar_entry(name: str, data: bytes) -> bytes:
    header = f"{name:<16}{0:<12}{0:<6}{0:<6}{100644:<8}{len(data):<10}`\n".encode("ascii")
    pad = b"\n" if len(data) % 2 else b""
    return header + data + pad

def make_tar_gz(files: list[tuple[str, bytes, int]]) -> bytes:
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for path, data, mode in files:
            info = tarfile.TarInfo(name=path)
            info.size = len(data)
            info.mode = mode
            info.mtime = 0
            tf.addfile(info, io.BytesIO(data))
    return buf.getvalue()

def main() -> None:
    if len(sys.argv) != 3:
        sys.exit("usage: build_nosignal_ipk.py <tools/tv-dir> <out.ipk>")
    tv_dir, out_ipk = sys.argv[1], sys.argv[2]
    app_root = f"usr/palm/applications/{APP_ID}"
    pkg_root = f"usr/palm/packages/{APP_ID}"
    appinfo = json.dumps({
        "id": APP_ID,
        "version": VERSION,
        "vendor": "Lumen",
        "type": "web",
        "main": "aerial.html",
        "title": "No Signal",
        "icon": "icon.png",
        "iconColor": "#000000",
        "bgColor": "#000000",
        "resolution": "1920x1080",
        "visible": False,
        "noSplashOnLaunch": True,
        "spinnerOnLaunch": False,
        "disableBackHistoryAPI": True,
        "requiredPermissions": ["all"],
    }, indent=2).encode("utf-8")
    packageinfo = json.dumps({
        "id": APP_ID,
        "version": VERSION,
        "app": APP_ID,
    }, indent=2).encode("utf-8")
    # 1x1 black PNG
    icon_png = (
        b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde"
        b"\x00\x00\x00\x0cIDATx\x9cc`\x00\x00\x00\x04\x00\x01\xf6\x178U\x00\x00\x00\x00IEND\xaeB`\x82"
    )

    data_dirs = [
        "usr",
        "usr/palm",
        "usr/palm/applications",
        "usr/palm/packages",
        app_root,
        f"{app_root}/fonts",
        pkg_root,
    ]
    data_files = [
        (f"{app_root}/appinfo.json", appinfo, 0o644),
        (f"{app_root}/icon.png", icon_png, 0o644),
        (f"{app_root}/aerial.html", open(os.path.join(tv_dir, "aerial.html"), "rb").read(), 0o644),
        (f"{app_root}/aerial-videos.json", open(os.path.join(tv_dir, "aerial-videos.json"), "rb").read(), 0o644),
        (f"{app_root}/fonts/Roboto-Medium.ttf", open(os.path.join(tv_dir, "Roboto-Medium.ttf"), "rb").read(), 0o644),
        (f"{app_root}/fonts/Roboto-Regular.ttf", open(os.path.join(tv_dir, "Roboto-Regular.ttf"), "rb").read(), 0o644),
        (f"{pkg_root}/packageinfo.json", packageinfo, 0o644),
    ]
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for d in data_dirs:
            info = tarfile.TarInfo(name=d)
            info.type = tarfile.DIRTYPE
            info.mode = 0o755
            info.mtime = 0
            tf.addfile(info)
        for path, data, mode in data_files:
            info = tarfile.TarInfo(name=path)
            info.size = len(data)
            info.mode = mode
            info.mtime = 0
            tf.addfile(info, io.BytesIO(data))
    data_tgz = buf.getvalue()
    installed_size = sum(len(data) for _, data, _ in data_files)
    control_text = (
        f"Package: {APP_ID}\n"
        f"Version: {VERSION}\n"
        "Section: misc\n"
        "Priority: optional\n"
        "Architecture: all\n"
        f"Installed-Size: {installed_size}\n"
        "Maintainer: Lumen <nobody@example.com>\n"
        "Description: Aerial No HDMI Signal player for Lumen\n"
        "webOS-Package-Format-Version: 2\n"
        "webOS-Packager-Version: x.y.x\n"
    ).encode("utf-8")
    control_tgz = make_tar_gz([("control", control_text, 0o644)])
    debian_binary = b"2.0\n"

    ipk = b"!<arch>\n" + ar_entry("debian-binary", debian_binary) + ar_entry("control.tar.gz", control_tgz) + ar_entry("data.tar.gz", data_tgz)
    os.makedirs(os.path.dirname(os.path.abspath(out_ipk)), exist_ok=True)
    with open(out_ipk, "wb") as f:
        f.write(ipk)

if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""BambuCam-HaYTooL — Masaustu ve CLI giris noktasi.

Bambu Lab P1S/P1P/A1/A1 mini kamerasini Bambu Studio acmadan ve LAN modunu
aktif etmeden dogrudan kendi yerel penceresinde (veya --web ile tarayicida)
izlemek icin hafif uygulama.

Kullanim:
    BambuCam.exe                         # Yerel masaustu penceresi (CMD yok)
    python bambu_cam.py --web            # Tarayici modunda baslat
    python bambu_cam.py --ip 192.168.1.100
    python bambu_cam.py --snapshot kare.jpg
"""

from __future__ import annotations

import argparse
import os
import sys
import threading
import webbrowser
from pathlib import Path

from bambucam import APP_DIR, __version__
from bambucam.camera import CameraManager, FrameStore
from bambucam.config import load_config, resolve_access_code
from bambucam.desktop import is_desktop_available, open_desktop_window
from bambucam.protocol import CAMERA_PORT, open_camera_socket, read_frame
from bambucam.server import create_server


def _ensure_stdio() -> None:
    """PyInstaller --noconsole modunda stdout/stderr None olabilir; guvenli yonlendir."""
    if sys.stdout is None:
        sys.stdout = open(os.devnull, "w", encoding="utf-8")  # noqa: SIM115
    if sys.stderr is None:
        sys.stderr = open(os.devnull, "w", encoding="utf-8")  # noqa: SIM115


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="BambuCam-HaYTooL — Bambu P1S/P1P/A1 kamerasini Bambu Studio olmadan izle"
    )
    parser.add_argument("--version", action="version", version=f"BambuCam-HaYTooL {__version__}")
    parser.add_argument("--ip", help="Yazici IP adresi")
    parser.add_argument("--port", type=int, help="Kamera portu (varsayilan 6000)")
    parser.add_argument("--serial", help="Yazici seri numarasi (access code secmek icin)")
    parser.add_argument("--access-code", help="Erisim kodu (verilmezse BambuStudio.conf'tan okunur)")
    parser.add_argument("--config", default=str(APP_DIR / "config.json"), help="config.json yolu")
    parser.add_argument("--bind", help="Web sunucusu adresi (varsayilan 127.0.0.1; telefon icin 0.0.0.0)")
    parser.add_argument("--http-port", type=int, help="Web sunucusu portu (varsayilan 8765)")
    parser.add_argument("--fps", type=float, help="En fazla kare/sn (varsayilan 5)")
    parser.add_argument("--snapshot", metavar="DOSYA", help="Tek kare yakala, kaydet ve cik")
    parser.add_argument("--web", action="store_true", help="Yerel pencere yerine tarayici modunda ac")
    parser.add_argument("--no-browser", action="store_true", help="Tarayiciyi otomatik acma (--web ile)")
    parser.add_argument("--debug", action="store_true", help="Her kare icin ayrintili log")
    return parser


def run_snapshot(ip: str, port: int, access_code: str, output_path: Path) -> int:
    try:
        sock = open_camera_socket(ip, port, access_code, timeout=10.0)
        try:
            frame = read_frame(sock)
        finally:
            sock.close()
        output_path.parent.mkdir(parents=True, exist_ok=True)
        output_path.write_bytes(frame)
        print(f"Kare kaydedildi: {output_path} ({len(frame)} bayt)")
        return 0
    except Exception as exc:  # noqa: BLE001
        print(f"Hata: kare alinamadi: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 1


def main() -> int:
    _ensure_stdio()
    args = build_parser().parse_args()

    config_path = Path(args.config)
    cfg = load_config(config_path)
    if args.ip:
        cfg["ip"] = args.ip
    if args.port:
        cfg["port"] = args.port
    if args.serial:
        cfg["serial"] = args.serial

    ip = str(cfg.get("ip") or "").strip()
    port = int(cfg.get("port") or CAMERA_PORT)
    access_code, _ = resolve_access_code(args.access_code, cfg)
    fps = args.fps or float(cfg.get("fps") or 5)
    bind = args.bind or str(cfg.get("bind") or "127.0.0.1")
    http_port = args.http_port if args.http_port is not None else int(cfg.get("http_port") or 8765)

    if args.snapshot:
        if not ip or not access_code:
            print("Hata: --snapshot icin --ip ve erisim kodu gereklidir.", file=sys.stderr)
            return 2
        return run_snapshot(ip, port, access_code, Path(args.snapshot))

    print(f"BambuCam-HaYTooL v{__version__}")
    store = FrameStore()
    manager = CameraManager(config_path, cfg, args.access_code, store, debug=args.debug)
    ok, info = manager.start_or_restart()
    if ok:
        print(f"Yazici: {ip}:{port}  (erisim kodu kaynagi: {info})")
    else:
        print(f"[kurulum] {info} — Ayarlar penceresinden yapilandirabilirsiniz.")

    try:
        server, bound_port = create_server(bind, http_port, store, manager, fps)
    except OSError as exc:
        print(f"Hata: {exc}", file=sys.stderr)
        manager.stop()
        return 1

    url_host = "127.0.0.1" if bind in ("0.0.0.0", "::") else bind
    url = f"http://{url_host}:{bound_port}/"
    use_desktop = not args.web and not args.no_browser and is_desktop_available()

    if use_desktop:
        server_thread = threading.Thread(target=server.serve_forever, daemon=True, name="bambu-http")
        server_thread.start()
        try:
            open_desktop_window(url, store, title="BambuCam — HaYTooL")
        finally:
            manager.stop()
            server.shutdown()
            server.server_close()
        return 0

    print(f"Tarayici adresi: {url}")
    if bind in ("0.0.0.0", "::"):
        print("UYARI: Sunucu tum ag arayuzlerine acik; ayni agdaki herkes kamerayi gorebilir.")
    print("Kapatmak icin Ctrl+C.")

    if not args.no_browser:
        threading.Timer(0.6, lambda: webbrowser.open(url)).start()

    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nKapatiliyor...")
    finally:
        manager.stop()
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Yerel HTTP sunucusu, statik web varliklari, REST API ve MJPEG akisi."""

from __future__ import annotations

import json
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import WEB_DIR, __version__
from .camera import CameraManager, FrameStore
from .config import read_all_access_codes_from_conf

STATIC_ASSETS = {
    "/": ("index.html", "text/html; charset=utf-8"),
    "/index.html": ("index.html", "text/html; charset=utf-8"),
    "/static/style.css": ("style.css", "text/css; charset=utf-8"),
    "/static/app.js": ("app.js", "application/javascript; charset=utf-8"),
}


class ViewerHandler(BaseHTTPRequestHandler):
    server_version = f"BambuCam/{__version__}"
    store: FrameStore
    manager: CameraManager

    def log_message(self, fmt: str, *args) -> None:  # sessiz HTTP logu
        pass

    def _is_local_client(self) -> bool:
        host = self.client_address[0] if self.client_address else ""
        return host in ("127.0.0.1", "::1", "::ffff:127.0.0.1")

    def _send(self, code: int, body: bytes, content_type: str) -> None:
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        try:
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            pass

    def _send_json(self, code: int, obj: dict) -> None:
        self._send(
            code,
            json.dumps(obj, ensure_ascii=False).encode("utf-8"),
            "application/json; charset=utf-8",
        )

    def _serve_static(self, filename: str, content_type: str) -> None:
        asset_path = WEB_DIR / filename
        try:
            data = asset_path.read_bytes()
        except OSError:
            self._send(500, b"web varligi okunamadi", "text/plain; charset=utf-8")
            return
        self._send(200, data, content_type)

    def do_GET(self) -> None:  # noqa: N802
        path = self.path.split("?", 1)[0]
        if path in STATIC_ASSETS:
            filename, content_type = STATIC_ASSETS[path]
            self._serve_static(filename, content_type)
        elif path == "/status":
            self._send_json(200, self.store.status())
        elif path == "/api/config":
            if not self._is_local_client():
                self._send_json(403, {"error": "Ayarlar yalnizca yerel bilgisayardan goruntulenebilir."})
                return
            self._send_json(200, self.manager.public_config())
        elif path == "/frame.jpg":
            frame = self.store.snapshot_frame(timeout=10.0)
            if frame is None:
                self._send(503, b"kamera hazir degil", "text/plain; charset=utf-8")
            else:
                self._send(200, frame, "image/jpeg")
        elif path == "/stream.mjpeg":
            self._stream()
        else:
            self._send(404, b"bulunamadi", "text/plain; charset=utf-8")

    def do_POST(self) -> None:  # noqa: N802
        path = self.path.split("?", 1)[0]
        if not self._is_local_client():
            self._send_json(403, {"error": "Ayar degisikligi yalnizca yerel bilgisayardan yapilabilir."})
            return

        if path == "/api/detect":
            entries, source_path = read_all_access_codes_from_conf()
            printers = [{"serial": s, "access_code": c} for s, c in entries.items()]
            self._send_json(200, {"ok": True, "source": source_path, "printers": printers})
            return

        if path == "/api/config":
            try:
                length = int(self.headers.get("Content-Length") or 0)
                if length <= 0 or length > 16384:
                    self._send_json(400, {"ok": False, "error": "Gecersiz istek boyutu."})
                    return
                raw = self.rfile.read(length)
                data = json.loads(raw.decode("utf-8"))
                if not isinstance(data, dict):
                    raise ValueError("JSON nesnesi bekleniyor")
            except (ValueError, UnicodeDecodeError) as exc:
                self._send_json(400, {"ok": False, "error": f"Gecersiz JSON: {exc}"})
                return

            ok, info = self.manager.update_config(data)
            if not ok:
                self._send_json(400, {"ok": False, "error": info})
            else:
                self._send_json(200, {"ok": True, "code_source": info})
            return

        self._send_json(404, {"error": "bulunamadi"})

    def _stream(self) -> None:
        self.send_response(200)
        self.send_header("Content-Type", "multipart/x-mixed-replace; boundary=frame")
        self.send_header("Cache-Control", "no-store, no-cache, must-revalidate")
        self.send_header("Pragma", "no-cache")
        self.send_header("Connection", "close")
        self.end_headers()

        last_seq = -1
        min_interval = 1.0 / max(1.0, float(self.server.stream_fps))  # type: ignore[attr-defined]
        try:
            while True:
                seq, frame = self.store.wait_next(last_seq, timeout=5.0)
                if frame is not None and seq != last_seq:
                    last_seq = seq
                    part = (
                        b"--frame\r\n"
                        b"Content-Type: image/jpeg\r\n"
                        + f"Content-Length: {len(frame)}\r\n\r\n".encode("ascii")
                        + frame
                        + b"\r\n"
                    )
                    self.wfile.write(part)
                    self.wfile.flush()
                    time.sleep(min_interval)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError, OSError):
            return


class ViewerServer(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, addr: tuple[str, int], handler, store: FrameStore, fps: float) -> None:
        super().__init__(addr, handler)
        self.store = store
        self.stream_fps = fps


def create_server(
    bind: str,
    start_port: int,
    store: FrameStore,
    manager: CameraManager,
    fps: float,
    port_range: int = 10,
) -> tuple[ViewerServer, int]:
    handler = type("BoundViewerHandler", (ViewerHandler,), {"store": store, "manager": manager})
    last_exc: OSError | None = None
    for candidate in range(start_port, start_port + port_range):
        try:
            return ViewerServer((bind, candidate), handler, store, fps), candidate
        except OSError as exc:
            last_exc = exc
    raise OSError(f"Web sunucusu baslatilamadi: {last_exc}")

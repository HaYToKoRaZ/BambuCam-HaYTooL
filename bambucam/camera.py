"""Thread-safe kare deposu, kamera akis is parcacigi ve canli yapilandirma yoneticisi."""

from __future__ import annotations

import ipaddress
import re
import socket
import threading
import time
from pathlib import Path

from . import __version__
from .config import resolve_access_code, save_config
from .protocol import CAMERA_PORT, open_camera_socket, read_frame

_HOSTNAME_RE = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?)*$")


def validate_host(host: str) -> str:
    value = host.strip()
    if not value or len(value) > 253:
        raise ValueError("Gecerli bir yazici IP adresi veya ana bilgisayar adi girin.")
    try:
        ipaddress.ip_address(value)
        return value
    except ValueError:
        if _HOSTNAME_RE.match(value):
            return value
    raise ValueError("Gecersiz IP adresi veya ana bilgisayar adi.")


def validate_port(port_value) -> int:
    try:
        port = int(port_value)
    except (TypeError, ValueError) as exc:
        raise ValueError("Port numarasi tam sayi olmalidir.") from exc
    if not (1 <= port <= 65535):
        raise ValueError("Port 1 ile 65535 arasinda olmalidir.")
    return port


class FrameStore:
    """Son kareyi ve durum bilgisini tutar (thread-safe)."""

    def __init__(self) -> None:
        self.cond = threading.Condition()
        self.frame: bytes | None = None
        self.seq = 0
        self.frames_total = 0
        self.last_frame_at = 0.0
        self.last_frame_interval = 0.0
        self.connected = False
        self.configured = False
        self.last_error = ""
        self._recent: list[float] = []

    def reset_for_reconfig(self, configured: bool, error: str = "") -> None:
        with self.cond:
            self.frame = None
            self.connected = False
            self.configured = configured
            self.last_error = error
            self._recent.clear()
            self.cond.notify_all()

    def publish(self, frame: bytes) -> None:
        now = time.time()
        with self.cond:
            if self.last_frame_at:
                self.last_frame_interval = now - self.last_frame_at
            self.frame = frame
            self.seq += 1
            self.frames_total += 1
            self.last_frame_at = now
            self._recent.append(now)
            cutoff = now - 5.0
            while self._recent and self._recent[0] < cutoff:
                self._recent.pop(0)
            self.connected = True
            self.configured = True
            self.last_error = ""
            self.cond.notify_all()

    def set_connected(self, value: bool, error: str = "") -> None:
        with self.cond:
            self.connected = value
            if error:
                self.last_error = error
            self.cond.notify_all()

    def wait_next(self, last_seq: int, timeout: float) -> tuple[int, bytes | None]:
        with self.cond:
            self.cond.wait_for(lambda: self.seq != last_seq or not self.connected, timeout=timeout)
            return self.seq, self.frame

    def snapshot_frame(self, timeout: float = 10.0) -> bytes | None:
        with self.cond:
            self.cond.wait_for(lambda: self.frame is not None, timeout=timeout)
            return self.frame

    def status(self) -> dict:
        now = time.time()
        with self.cond:
            recent = [t for t in self._recent if t >= now - 5.0]
            fps = (len(recent) - 1) / (recent[-1] - recent[0]) if len(recent) >= 2 else 0.0
            return {
                "version": __version__,
                "configured": self.configured,
                "connected": self.connected,
                "frames_total": self.frames_total,
                "last_frame_age": round(now - self.last_frame_at, 2) if self.last_frame_at else None,
                "frame_interval": round(self.last_frame_interval, 2),
                "fps": round(fps, 2),
                "error": self.last_error,
                "seq": self.seq,
            }


class CameraThread(threading.Thread):
    def __init__(self, ip: str, port: int, access_code: str, store: FrameStore, debug: bool = False) -> None:
        super().__init__(daemon=True, name="bambu-camera")
        self.ip = ip
        self.port = port
        self.access_code = access_code
        self.store = store
        self.debug = debug
        self.stop_event = threading.Event()
        self._sock_lock = threading.Lock()
        self._sock: socket.socket | None = None

    def stop(self) -> None:
        self.stop_event.set()
        with self._sock_lock:
            if self._sock is not None:
                try:
                    self._sock.close()
                except OSError:
                    pass

    def _log(self, msg: str) -> None:
        print(f"[{time.strftime('%H:%M:%S')}] {msg}", flush=True)

    def run(self) -> None:
        backoff = 1.0
        while not self.stop_event.is_set():
            sock = None
            try:
                self._log(f"kameraya baglaniliyor: {self.ip}:{self.port}")
                sock = open_camera_socket(self.ip, self.port, self.access_code)
                with self._sock_lock:
                    self._sock = sock
                self._log("baglanti kuruldu, kareler bekleniyor...")
                backoff = 1.0
                while not self.stop_event.is_set():
                    frame = read_frame(sock)
                    self.store.publish(frame)
                    if self.debug:
                        self._log(f"kare #{self.store.frames_total}: {len(frame)} bayt")
            except Exception as exc:  # noqa: BLE001 - yeniden baglanmaya devam et
                if self.stop_event.is_set():
                    break
                msg = f"{type(exc).__name__}: {exc}"
                self.store.set_connected(False, msg)
                self._log(f"kamera hatasi: {msg} - {backoff:.0f} sn sonra tekrar denenecek")
                if self.stop_event.wait(backoff):
                    break
                backoff = min(backoff * 2, 10.0)
            finally:
                with self._sock_lock:
                    self._sock = None
                if sock is not None:
                    try:
                        sock.close()
                    except OSError:
                        pass
                self.store.set_connected(False)


class CameraManager:
    """Kamera is parcacigini ve canli ayar guncellemelerini yonetir."""

    def __init__(
        self,
        config_path: Path,
        cfg: dict,
        cli_access_code: str | None,
        store: FrameStore,
        debug: bool = False,
    ) -> None:
        self.lock = threading.Lock()
        self.config_path = config_path
        self.cfg = dict(cfg)
        self.cli_access_code = cli_access_code
        self.store = store
        self.debug = debug
        self.thread: CameraThread | None = None
        self.code_source = "bulunamadi"

    def start_or_restart(self) -> tuple[bool, str]:
        with self.lock:
            if self.thread is not None:
                self.thread.stop()
                self.thread = None

            ip = str(self.cfg.get("ip") or "").strip()
            port = int(self.cfg.get("port") or CAMERA_PORT)
            access_code, source = resolve_access_code(self.cli_access_code, self.cfg)
            self.code_source = source

            if not ip or not access_code:
                missing = []
                if not ip:
                    missing.append("Yazici IP")
                if not access_code:
                    missing.append("Erisim kodu")
                msg = "Kurulum gerekli: " + ", ".join(missing)
                self.store.reset_for_reconfig(configured=False, error=msg)
                return False, msg

            self.store.reset_for_reconfig(configured=True, error="")
            self.thread = CameraThread(ip, port, access_code, self.store, debug=self.debug)
            self.thread.start()
            return True, source

    def update_config(self, updates: dict) -> tuple[bool, str]:
        with self.lock:
            new_cfg = dict(self.cfg)
            if "ip" in updates:
                try:
                    new_cfg["ip"] = validate_host(str(updates["ip"] or ""))
                except ValueError as exc:
                    return False, str(exc)
            if "serial" in updates:
                new_cfg["serial"] = str(updates["serial"] or "").strip()[:64]
            if "port" in updates and updates["port"] not in (None, ""):
                try:
                    new_cfg["port"] = validate_port(updates["port"])
                except ValueError as exc:
                    return False, str(exc)
            if "access_code" in updates:
                code_val = str(updates["access_code"] or "").strip()
                if len(code_val) > 64:
                    return False, "Erisim kodu cok uzun."
                if code_val:
                    new_cfg["access_code"] = code_val
                    self.cli_access_code = None
                elif updates.get("clear_access_code"):
                    new_cfg["access_code"] = ""
                    self.cli_access_code = None

            save_config(self.config_path, new_cfg)
            self.cfg = new_cfg

        return self.start_or_restart()

    def public_config(self) -> dict:
        with self.lock:
            code, source = resolve_access_code(self.cli_access_code, self.cfg)
            return {
                "ip": str(self.cfg.get("ip") or ""),
                "serial": str(self.cfg.get("serial") or ""),
                "port": int(self.cfg.get("port") or CAMERA_PORT),
                "has_access_code": bool(code),
                "code_source": source,
            }

    def reset_config(self) -> None:
        with self.lock:
            if self.thread is not None:
                self.thread.stop()
                self.thread = None
            self.cli_access_code = None
            self.cfg["ip"] = ""
            self.cfg["serial"] = ""
            self.cfg["access_code"] = ""
            self.cfg["port"] = CAMERA_PORT
            save_config(self.config_path, self.cfg)
            self.store.reset_for_reconfig(
                configured=False,
                error="Kurulum gerekli: Yazici IP, Erisim kodu",
            )

    def stop(self) -> None:
        with self.lock:
            if self.thread is not None:
                self.thread.stop()
                self.thread = None

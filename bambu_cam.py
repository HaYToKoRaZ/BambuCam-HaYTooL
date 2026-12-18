#!/usr/bin/env python3
"""BambuCam-HaYTooL — Bambu Lab P1S/P1P/A1/A1 mini kamera izleyici.

Bambu Studio'yu acmadan ve LAN modunu aktif etmeden kameraya dogrudan
TLS (port 6000) uzerinden baglanir, gelen JPEG karelerini yerel bir web
sunucusu uzerinden tarayiciya aktarir. Sadece Python standart kutuphanesi
kullanilir.

Kullanim:
    BambuCam.exe                         # config.json ile veya Web Kurulum ile baslat
    python bambu_cam.py --ip 192.168.1.100
    python bambu_cam.py --snapshot kare.jpg
    python bambu_cam.py --access-code 12345678
"""

from __future__ import annotations

import argparse
import json
import os
import re
import socket
import ssl
import struct
import sys
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

__version__ = "1.0.0"

if getattr(sys, "frozen", False):
    APP_DIR = Path(sys.executable).resolve().parent
else:
    APP_DIR = Path(__file__).resolve().parent

DEFAULT_CONFIG = {
    "ip": "",
    "serial": "",
    "access_code": "",
    "port": 6000,
    "http_port": 8765,
    "bind": "127.0.0.1",
    "fps": 5,
}

CAMERA_PORT = 6000
AUTH_MAGIC = 0x40
AUTH_CMD = 0x3000
JPEG_SOI = b"\xff\xd8"
MAX_FRAME_SIZE = 10_000_000


# --------------------------------------------------------------------------
# Yapilandirma / erisim kodu
# --------------------------------------------------------------------------

def load_config(path: Path) -> dict:
    cfg = dict(DEFAULT_CONFIG)
    if path.exists():
        try:
            with path.open("r", encoding="utf-8") as fh:
                data = json.load(fh)
            if isinstance(data, dict):
                cfg.update({k: v for k, v in data.items() if v is not None})
        except (OSError, ValueError) as exc:
            print(f"[uyari] config okunamadi ({path}): {exc}", file=sys.stderr)
    return cfg


def save_config(path: Path, cfg: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "ip": str(cfg.get("ip") or "").strip(),
        "serial": str(cfg.get("serial") or "").strip(),
        "port": int(cfg.get("port") or CAMERA_PORT),
        "http_port": int(cfg.get("http_port") or 8765),
        "bind": str(cfg.get("bind") or "127.0.0.1").strip() or "127.0.0.1",
        "fps": float(cfg.get("fps") or 5),
    }
    access_code = str(cfg.get("access_code") or "").strip()
    if access_code:
        payload["access_code"] = access_code
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    tmp.replace(path)


def bambu_conf_candidates() -> list[Path]:
    """Bambu Studio ayar dosyasinin olasi yerleri (salt okunur)."""
    candidates: list[Path] = []
    appdata = os.environ.get("APPDATA")
    if appdata:
        candidates.append(Path(appdata) / "BambuStudio" / "BambuStudio.conf")
    if sys.platform == "darwin":
        candidates.append(
            Path.home() / "Library" / "Application Support" / "BambuStudio" / "BambuStudio.conf"
        )
    else:
        candidates.append(Path.home() / ".config" / "BambuStudio" / "BambuStudio.conf")
    candidates.append(APP_DIR / "BambuStudio.conf")
    return candidates


def read_all_access_codes_from_conf() -> tuple[dict[str, str], str]:
    """BambuStudio.conf icindeki tum (serial -> access_code) eslesmelerini okur."""
    for path in bambu_conf_candidates():
        if not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        m = re.search(r'"access_code"\s*:\s*\{([^}]*)\}', text, re.S)
        if not m:
            continue
        entries = {
            k: v
            for k, v in re.findall(r'"([^"]+)"\s*:\s*"([^"]*)"', m.group(1))
            if v
        }
        if entries:
            return entries, str(path)
    return {}, ""


def read_access_code_from_conf(serial: str) -> str | None:
    """BambuStudio.conf icindeki access_code bolumunden kodu okur."""
    entries, _ = read_all_access_codes_from_conf()
    if not entries:
        return None
    if serial:
        return entries.get(serial)
    if len(entries) == 1:
        return next(iter(entries.values()))
    return None


def resolve_access_code(cli_value: str | None, cfg: dict) -> tuple[str | None, str]:
    if cli_value:
        return cli_value.strip(), "komut satiri"
    env_value = os.environ.get("BAMBU_ACCESS_CODE")
    if env_value:
        return env_value.strip(), "BAMBU_ACCESS_CODE ortam degiskeni"
    if cfg.get("access_code"):
        return str(cfg["access_code"]).strip(), "config.json"
    code = read_access_code_from_conf(str(cfg.get("serial") or "").strip())
    if code:
        return code, "BambuStudio.conf"
    return None, "bulunamadi"


# --------------------------------------------------------------------------
# Kamera baglantisi
# --------------------------------------------------------------------------

def build_auth_payload(access_code: str) -> bytes:
    """P1/P1P/A1/A1 mini 'chamber image' 80 baytlik kimlik dogrulama paketi."""
    return struct.pack(
        "<II8s32s32s",
        AUTH_MAGIC,
        AUTH_CMD,
        b"\x00" * 8,
        b"bblp".ljust(32, b"\x00"),
        access_code.encode("utf-8").ljust(32, b"\x00"),
    )


def recv_exactly(sock: socket.socket, size: int) -> bytes:
    chunks: list[bytes] = []
    remaining = size
    while remaining > 0:
        chunk = sock.recv(min(65536, remaining))
        if not chunk:
            raise ConnectionError("yazici baglantiyi kapatti")
        chunks.append(chunk)
        remaining -= len(chunk)
    return b"".join(chunks)


def open_camera_socket(ip: str, port: int, access_code: str, timeout: float = 10.0) -> socket.socket:
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    raw = socket.create_connection((ip, port), timeout=timeout)
    try:
        sock = ctx.wrap_socket(raw, server_hostname=ip)
    except Exception:
        raw.close()
        raise
    sock.settimeout(timeout)
    sock.sendall(build_auth_payload(access_code))
    return sock


def read_frame(sock: socket.socket) -> bytes:
    """Tek bir JPEG karesi okur: 16 bayt baslik + payload_size kadar JPEG."""
    header = recv_exactly(sock, 16)
    (payload_size,) = struct.unpack("<I", header[:4])
    if payload_size == 0 or payload_size > MAX_FRAME_SIZE:
        raise ValueError(f"gecersiz kare boyutu: {payload_size}")
    payload = recv_exactly(sock, payload_size)
    if not payload.startswith(JPEG_SOI):
        raise ValueError("gelen veri JPEG degil (erisim kodu yanlis olabilir)")
    return payload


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
                new_cfg["ip"] = str(updates["ip"] or "").strip()
            if "serial" in updates:
                new_cfg["serial"] = str(updates["serial"] or "").strip()
            if "port" in updates and updates["port"]:
                new_cfg["port"] = int(updates["port"])
            if "access_code" in updates:
                code_val = str(updates["access_code"] or "").strip()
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
                "config_path": str(self.config_path),
            }

    def stop(self) -> None:
        with self.lock:
            if self.thread is not None:
                self.thread.stop()
                self.thread = None


# --------------------------------------------------------------------------
# Web arayuzu
# --------------------------------------------------------------------------

PAGE = """<!doctype html>
<html lang="tr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BambuCam — HaYTooL</title>
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  body { margin: 0; min-height: 100vh; background: #0d1014; color: #e6edf3;
         font-family: "Segoe UI", system-ui, sans-serif; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 10px; padding: 12px 18px;
           background: #151b23; border-bottom: 1px solid #232c37; flex-wrap: wrap; }
  h1 { font-size: 15px; font-weight: 600; margin: 0 8px 0 0; letter-spacing: .3px; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: #6b7280; flex: none; }
  .dot.ok { background: #22c55e; box-shadow: 0 0 8px #22c55e88; }
  .dot.warn { background: #f59e0b; box-shadow: 0 0 8px #f59e0b88; }
  .dot.err { background: #ef4444; }
  #status { font-size: 12px; color: #9aa7b4; }
  .spacer { flex: 1; }
  button, a.btn { background: #1f2937; color: #e6edf3; border: 1px solid #334155;
                  border-radius: 7px; padding: 7px 12px; font-size: 12px; cursor: pointer;
                  text-decoration: none; display: inline-flex; align-items: center; gap: 6px; }
  button:hover, a.btn:hover { background: #273449; }
  button.primary { background: #16a34a; border-color: #22c55e; color: #fff; font-weight: 600; }
  button.primary:hover { background: #15803d; }
  main { flex: 1; display: flex; align-items: center; justify-content: center; padding: 16px; }
  .stage { position: relative; max-width: 100%; }
  #cam { display: block; max-width: 100%; max-height: calc(100vh - 130px);
         border-radius: 10px; background: #000; }
  #cam.rot { transform: rotate(180deg); }
  .stage:fullscreen { display: flex; align-items: center; justify-content: center; background: #000; }
  .stage:fullscreen #cam { max-height: 100vh; border-radius: 0; }
  .empty { text-align: center; padding: 36px 24px; max-width: 460px; background: #151b23;
           border: 1px solid #232c37; border-radius: 12px; }
  .empty h2 { margin: 0 0 8px; font-size: 17px; }
  .empty p { margin: 0 0 18px; font-size: 13px; color: #9aa7b4; line-height: 1.5; }
  .hidden { display: none !important; }
  footer { padding: 8px 18px 14px; font-size: 11px; color: #64748b; text-align: center; }

  /* Ayarlar modali */
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, .68); display: flex;
              align-items: center; justify-content: center; padding: 16px; z-index: 50; }
  .modal { width: 100%; max-width: 440px; background: #151b23; border: 1px solid #2b3645;
           border-radius: 12px; padding: 20px; box-shadow: 0 20px 50px rgba(0, 0, 0, .5); }
  .modal h2 { margin: 0 0 4px; font-size: 16px; }
  .modal .sub { margin: 0 0 16px; font-size: 12px; color: #9aa7b4; line-height: 1.45; }
  .field { margin-bottom: 12px; }
  .field label { display: block; font-size: 12px; color: #cbd5e1; margin-bottom: 5px; }
  .field input, .field select {
    width: 100%; background: #0d1014; color: #e6edf3; border: 1px solid #334155;
    border-radius: 7px; padding: 8px 10px; font-size: 13px; outline: none;
  }
  .field input:focus, .field select:focus { border-color: #22c55e; }
  .row { display: flex; gap: 8px; align-items: center; }
  .row > input { flex: 1; }
  .hint { font-size: 11px; color: #94a3b8; margin-top: 4px; }
  .msg { font-size: 12px; padding: 8px 10px; border-radius: 7px; margin: 10px 0 0; }
  .msg.ok { background: #14532d66; border: 1px solid #16a34a; color: #bbf7d0; }
  .msg.err { background: #7f1d1d66; border: 1px solid #dc2626; color: #fecaca; }
  .actions { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-top: 16px; }
  .actions-right { display: flex; gap: 8px; }
</style>
</head>
<body>
<header>
  <span id="dot" class="dot"></span>
  <h1>BambuCam</h1>
  <span id="status">baglaniyor...</span>
  <span class="spacer"></span>
  <button id="rot" title="Goruntuyu 180 derece cevir">Dondur 180&deg;</button>
  <a class="btn" href="/frame.jpg" target="_blank" rel="noopener">Kare al</a>
  <button id="fs">Tam ekran</button>
  <button id="btnSettings">Ayarlar</button>
</header>
<main>
  <div class="stage" id="stage">
    <img id="cam" alt="Kamera goruntusu" src="/stream.mjpeg">
  </div>
  <div class="empty hidden" id="emptyBox">
    <h2>Yazici henuz ayarlanmadi</h2>
    <p>Bambu P1S / P1P / A1 yazicinizin yerel IP adresini ve erisim kodunu girin.
       Bambu Studio bu bilgisayarda kuruluysa kodu tek tikla otomatik cekebilirsiniz.</p>
    <button class="primary" id="btnOpenSetup">Kurulumu Baslat</button>
  </div>
</main>
<footer>BambuCam-HaYTooL &middot; Kareler dogrudan yazicidan gelir (P1S ~0.7 fps).</footer>

<div class="backdrop hidden" id="settingsBackdrop">
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
    <h2 id="modalTitle">Yazici Ayarlari</h2>
    <p class="sub">Ayarlar uygulama klasorundeki <code>config.json</code> dosyasina kaydedilir ve hemen uygulanir.</p>

    <div class="field">
      <label for="inpIp">Yazici IP Adresi *</label>
      <input id="inpIp" type="text" placeholder="ornegin 192.168.1.45" autocomplete="off">
      <div class="hint">Yazici ekranindan: Ayarlar &rarr; WLAN bolumunde gorunur.</div>
    </div>

    <div class="field">
      <label for="inpCode">Erisim Kodu (Access Code)</label>
      <div class="row">
        <input id="inpCode" type="password" placeholder="8 haneli erisim kodu" autocomplete="off">
        <button type="button" id="btnToggleCode">Goster</button>
      </div>
      <div class="hint" id="codeHint">Yazici ekranindan veya Bambu Studio'dan otomatik alinabilir.</div>
    </div>

    <div class="field">
      <label for="inpSerial">Seri Numarasi (opsiyonel)</label>
      <input id="inpSerial" type="text" placeholder="Birden fazla yazici varsa secim icin" autocomplete="off">
    </div>

    <div class="field hidden" id="printerPickerWrap">
      <label for="printerPicker">Bambu Studio'da Bulunan Yazicilar</label>
      <select id="printerPicker"></select>
    </div>

    <div id="modalMsg" class="msg hidden"></div>

    <div class="actions">
      <button type="button" id="btnDetect">Bambu Studio'dan Bul</button>
      <div class="actions-right">
        <button type="button" id="btnCancel">Kapat</button>
        <button type="button" class="primary" id="btnSave">Kaydet ve Baglan</button>
      </div>
    </div>
  </div>
</div>

<script>
const $ = (id) => document.getElementById(id);
const dot = $('dot'), statusEl = $('status'), cam = $('cam');
const stage = $('stage'), emptyBox = $('emptyBox');
const backdrop = $('settingsBackdrop'), modalMsg = $('modalMsg');
let autoSetupShown = false;
let detectedPrinters = [];

$('rot').addEventListener('click', () => {
  cam.classList.toggle('rot');
  try { localStorage.setItem('bambu.cam.rot', cam.classList.contains('rot') ? '1' : '0'); } catch (e) {}
});
try { if (localStorage.getItem('bambu.cam.rot') === '1') cam.classList.add('rot'); } catch (e) {}

$('fs').addEventListener('click', () => {
  if (document.fullscreenElement) document.exitFullscreen();
  else if (stage.requestFullscreen) stage.requestFullscreen();
});

function showMsg(text, ok) {
  modalMsg.textContent = text;
  modalMsg.className = 'msg ' + (ok ? 'ok' : 'err');
}
function clearMsg() {
  modalMsg.className = 'msg hidden';
  modalMsg.textContent = '';
}

async function openSettings() {
  clearMsg();
  $('printerPickerWrap').classList.add('hidden');
  try {
    const r = await fetch('/api/config', { cache: 'no-store' });
    if (r.ok) {
      const c = await r.json();
      $('inpIp').value = c.ip || '';
      $('inpSerial').value = c.serial || '';
      $('inpCode').value = '';
      $('codeHint').textContent = c.has_access_code
        ? 'Mevcut kod kaynagi: ' + c.code_source + ' (degistirmek istemiyorsaniz bos birakin).'
        : 'Yazici ekranindan veya Bambu Studio ile otomatik alinabilir.';
    }
  } catch (e) {}
  backdrop.classList.remove('hidden');
  $('inpIp').focus();
}

function closeSettings() {
  backdrop.classList.add('hidden');
}

$('btnSettings').addEventListener('click', openSettings);
$('btnOpenSetup').addEventListener('click', openSettings);
$('btnCancel').addEventListener('click', closeSettings);
backdrop.addEventListener('click', (e) => { if (e.target === backdrop) closeSettings(); });

$('btnToggleCode').addEventListener('click', () => {
  const inp = $('inpCode');
  const show = inp.type === 'password';
  inp.type = show ? 'text' : 'password';
  $('btnToggleCode').textContent = show ? 'Gizle' : 'Goster';
});

$('btnDetect').addEventListener('click', async () => {
  clearMsg();
  try {
    const r = await fetch('/api/detect', { method: 'POST' });
    const d = await r.json();
    if (!r.ok) {
      showMsg(d.error || 'Otomatik tespit yapilamadi.', false);
      return;
    }
    detectedPrinters = d.printers || [];
    if (!detectedPrinters.length) {
      showMsg('BambuStudio.conf icinde erisim kodu bulunamadi.', false);
      return;
    }
    if (detectedPrinters.length === 1) {
      $('inpSerial').value = detectedPrinters[0].serial;
      $('inpCode').value = detectedPrinters[0].access_code;
      showMsg('Bambu Studio ayarlarindan 1 yazici bulundu ve dolduruldu.', true);
    } else {
      const sel = $('printerPicker');
      sel.innerHTML = '';
      detectedPrinters.forEach((p, idx) => {
        const opt = document.createElement('option');
        opt.value = String(idx);
        opt.textContent = p.serial;
        sel.appendChild(opt);
      });
      $('printerPickerWrap').classList.remove('hidden');
      $('inpSerial').value = detectedPrinters[0].serial;
      $('inpCode').value = detectedPrinters[0].access_code;
      showMsg(detectedPrinters.length + ' yazici bulundu. Listeden secip kaydedin.', true);
    }
  } catch (e) {
    showMsg('Sunucuya ulasilamadi.', false);
  }
});

$('printerPicker').addEventListener('change', (e) => {
  const p = detectedPrinters[Number(e.target.value)];
  if (p) {
    $('inpSerial').value = p.serial;
    $('inpCode').value = p.access_code;
  }
});

$('btnSave').addEventListener('click', async () => {
  clearMsg();
  const ip = $('inpIp').value.trim();
  const serial = $('inpSerial').value.trim();
  const access_code = $('inpCode').value.trim();
  if (!ip) {
    showMsg('Yazici IP adresi bos olamaz.', false);
    return;
  }
  try {
    const r = await fetch('/api/config', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ ip, serial, access_code })
    });
    const d = await r.json();
    if (!r.ok || !d.ok) {
      showMsg(d.error || 'Ayarlar kaydedilemedi.', false);
      return;
    }
    showMsg('Kaydedildi! Kameraya baglaniliyor...', true);
    cam.src = '/stream.mjpeg?t=' + Date.now();
    setTimeout(() => { closeSettings(); poll(); }, 700);
  } catch (e) {
    showMsg('Kaydetme sirasinda hata olustu.', false);
  }
});

async function poll() {
  try {
    const r = await fetch('/status', { cache: 'no-store' });
    const s = await r.json();
    if (!s.configured) {
      dot.className = 'dot warn';
      statusEl.textContent = s.error || 'Kurulum bekleniyor';
      stage.classList.add('hidden');
      emptyBox.classList.remove('hidden');
      if (!autoSetupShown) {
        autoSetupShown = true;
        openSettings();
      }
      return;
    }
    stage.classList.remove('hidden');
    emptyBox.classList.add('hidden');
    if (s.connected) {
      dot.className = 'dot ok';
      statusEl.textContent = 'Bagli' + (s.last_frame_age != null ? ' - son kare ' + s.last_frame_age + ' sn once' : '') +
        ' - ' + s.fps.toFixed(1) + ' fps - ' + s.frames_total + ' kare';
    } else {
      dot.className = 'dot err';
      statusEl.textContent = s.error ? 'Baglanti yok: ' + s.error : 'Baglanti yok, deneniyor...';
    }
  } catch (e) {
    dot.className = 'dot err';
    statusEl.textContent = 'Sunucuya ulasilamiyor';
  }
}
poll();
setInterval(poll, 2000);

cam.addEventListener('error', () => {
  setTimeout(() => { cam.src = '/stream.mjpeg?t=' + Date.now(); }, 3000);
});
</script>
</body>
</html>
"""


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
        self._send(code, json.dumps(obj, ensure_ascii=False).encode("utf-8"), "application/json; charset=utf-8")

    def do_GET(self) -> None:  # noqa: N802
        path = self.path.split("?", 1)[0]
        if path in ("/", "/index.html"):
            self._send(200, PAGE.encode("utf-8"), "text/html; charset=utf-8")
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


# --------------------------------------------------------------------------
# Ana akis
# --------------------------------------------------------------------------

def main() -> int:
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
    parser.add_argument("--fps", type=float, help="Tarayiciya gonderilecek en fazla kare/sn (varsayilan 5)")
    parser.add_argument("--snapshot", metavar="DOSYA", help="Tek kare yakala, kaydet ve cik")
    parser.add_argument("--no-browser", action="store_true", help="Tarayiciyi otomatik acma")
    parser.add_argument("--debug", action="store_true", help="Her kare icin ayrintili log")
    args = parser.parse_args()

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
    access_code, code_source = resolve_access_code(args.access_code, cfg)
    fps = args.fps or float(cfg.get("fps") or 5)
    bind = args.bind or str(cfg.get("bind") or "127.0.0.1")
    http_port = args.http_port if args.http_port is not None else int(cfg.get("http_port") or 8765)

    if args.snapshot:
        if not ip or not access_code:
            print("Hata: --snapshot icin --ip ve erisim kodu gereklidir.", file=sys.stderr)
            return 2
        try:
            sock = open_camera_socket(ip, port, access_code, timeout=10.0)
            try:
                frame = read_frame(sock)
            finally:
                sock.close()
            out = Path(args.snapshot)
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(frame)
            print(f"Kare kaydedildi: {out} ({len(frame)} bayt)")
            return 0
        except Exception as exc:  # noqa: BLE001
            print(f"Hata: kare alinamadi: {type(exc).__name__}: {exc}", file=sys.stderr)
            return 1

    print(f"BambuCam-HaYTooL v{__version__}")
    store = FrameStore()
    manager = CameraManager(config_path, cfg, args.access_code, store, debug=args.debug)
    ok, info = manager.start_or_restart()
    if ok:
        print(f"Yazici: {ip}:{port}  (erisim kodu kaynagi: {info})")
    else:
        print(f"[kurulum] {info} — tarayicida Ayarlar penceresinden yapilandirabilirsiniz.")

    handler = type("BoundViewerHandler", (ViewerHandler,), {"store": store, "manager": manager})
    server = None
    last_exc: OSError | None = None
    for candidate in range(http_port, http_port + 10):
        try:
            server = ViewerServer((bind, candidate), handler, store, fps)
            http_port = candidate
            break
        except OSError as exc:
            last_exc = exc
    if server is None:
        print(f"Hata: web sunucusu baslatilamadi: {last_exc}", file=sys.stderr)
        return 1

    url_host = "127.0.0.1" if bind in ("0.0.0.0", "::") else bind
    url = f"http://{url_host}:{http_port}/"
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

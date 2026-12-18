"""Yerel masaustu penceresi (Windows Edge WebView2 / pywebview).

CMD penceresi ve dis tarayici olmadan kamera yayinini dogrudan uygulama
penceresi icinde gosterir; yerel tam ekran ve 'Farkli Kaydet' kare kaydi
icin JS koprusu (window.pywebview.api) sunar.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

from .camera import FrameStore


def is_desktop_available() -> bool:
    try:
        import webview  # noqa: F401
    except ImportError:
        return False
    return True


class DesktopAPI:
    """WebView2 arayuzunden cagrılabilen yerel masaustu islemleri."""

    def __init__(self, store: FrameStore) -> None:
        self._store = store
        self._window = None
        self._is_fullscreen = False

    def bind_window(self, window) -> None:
        self._window = window

    def toggle_fullscreen(self) -> dict:
        if self._window is None:
            return {"ok": False, "fullscreen": False}
        self._window.toggle_fullscreen()
        self._is_fullscreen = not self._is_fullscreen
        return {"ok": True, "fullscreen": self._is_fullscreen}

    def exit_fullscreen(self) -> dict:
        if self._window is not None and self._is_fullscreen:
            self._window.toggle_fullscreen()
            self._is_fullscreen = False
        return {"ok": True, "fullscreen": self._is_fullscreen}

    def save_snapshot(self) -> dict:
        if self._window is None:
            return {"ok": False, "error": "Pencere hazir degil."}

        frame = self._store.snapshot_frame(timeout=5.0)
        if frame is None:
            return {"ok": False, "error": "Henuz kamera karesi alinmadi."}

        import webview

        pictures = Path.home() / "Pictures"
        default_dir = pictures if pictures.is_dir() else Path.home()
        default_name = f"bambucam_{time.strftime('%Y-%m-%d_%H-%M-%S')}.jpg"

        dialog_type = getattr(webview, "FileDialog", None)
        save_mode = dialog_type.SAVE if dialog_type is not None else webview.SAVE_DIALOG
        result = self._window.create_file_dialog(
            save_mode,
            directory=str(default_dir),
            save_filename=default_name,
            file_types=("JPEG Goruntusu (*.jpg)",),
        )
        if not result:
            return {"ok": False, "cancelled": True}

        target = Path(result[0] if isinstance(result, (list, tuple)) else result)
        if target.suffix.lower() not in (".jpg", ".jpeg"):
            target = target.with_suffix(".jpg")
        try:
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(frame)
        except OSError as exc:
            return {"ok": False, "error": f"Dosya yazilamadi: {exc}"}
        return {"ok": True, "path": str(target), "filename": target.name}


def open_desktop_window(url: str, store: FrameStore, title: str = "BambuCam — HaYTooL") -> bool:
    """Yerel pencereyi acar ve pencere kapanana kadar bloklar."""
    try:
        import webview
    except ImportError:
        return False

    api = DesktopAPI(store)
    window = webview.create_window(
        title=title,
        url=url,
        width=1060,
        height=700,
        min_size=(640, 420),
        background_color="#0d1014",
        text_select=False,
        js_api=api,
    )
    api.bind_window(window)
    gui = "edgechromium" if sys.platform == "win32" else None
    webview.start(gui=gui)
    return True

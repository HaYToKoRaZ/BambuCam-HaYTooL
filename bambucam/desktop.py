"""Yerel masaustu penceresi (Windows Edge WebView2 / pywebview) ve sistem tepsisi.

CMD penceresi ve dis tarayici olmadan kamera yayinini dogrudan uygulama
penceresi icinde gosterir; yerel tam ekran, 'Farkli Kaydet' kare kaydi
ve saatin yaninda sistem tepsisi simgesi sunar.
"""

from __future__ import annotations

import sys
import time
from pathlib import Path

from .camera import FrameStore
from .tray import TrayController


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
        self._is_visible = True
        self._quitting = False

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

    def show_window(self) -> None:
        if self._window is None:
            return
        self._window.show()
        try:
            self._window.restore()
        except Exception:  # noqa: BLE001
            pass
        self._is_visible = True

    def hide_window(self) -> None:
        if self._window is None:
            return
        self._window.hide()
        self._is_visible = False

    def toggle_window(self) -> None:
        if self._is_visible:
            self.hide_window()
        else:
            self.show_window()

    def request_quit(self) -> None:
        self._quitting = True
        if self._window is not None:
            try:
                self._window.destroy()
            except Exception:  # noqa: BLE001
                pass

    def should_allow_close(self) -> bool:
        return self._quitting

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
    """Yerel pencereyi ve sistem tepsisi simgesini baslatir."""
    try:
        import webview
    except ImportError:
        return False

    api = DesktopAPI(store)
    window = webview.create_window(
        title=title,
        url=url,
        width=1060,
        height=640,
        min_size=(640, 400),
        background_color="#000000",
        text_select=False,
        js_api=api,
    )
    api.bind_window(window)

    tray_active = False

    def _on_tray_snapshot() -> None:
        api.show_window()
        api.save_snapshot()

    def _on_tray_fullscreen() -> None:
        api.show_window()
        api.toggle_fullscreen()

    tray = TrayController(
        on_toggle_window=api.toggle_window,
        on_fullscreen=_on_tray_fullscreen,
        on_snapshot=_on_tray_snapshot,
        on_quit=api.request_quit,
    )

    def _on_closing():
        # Tepsi simgesi aktifse X'e basinca uygulamayi kapatmak yerine tepsiye gizle
        if tray_active and not api.should_allow_close():
            api.hide_window()
            return False
        return True

    window.events.closing += _on_closing
    tray_active = tray.start()

    gui = "edgechromium" if sys.platform == "win32" else None
    try:
        webview.start(gui=gui)
    finally:
        tray.stop()
    return True

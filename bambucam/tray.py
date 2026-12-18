"""Windows sistem tepsisi (saatin yanindaki simge) yoneticisi."""

from __future__ import annotations

from collections.abc import Callable

from . import ASSETS_DIR


def _load_tray_image():
    from PIL import Image, ImageDraw

    ico_path = ASSETS_DIR / "icon.ico"
    if ico_path.is_file():
        try:
            return Image.open(ico_path)
        except OSError:
            pass

    # Yedek: ikon dosyasi bulunamazsa bellek icinde ciz
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([4, 4, 60, 60], radius=14, fill=(17, 24, 34, 255), outline=(34, 197, 94, 255), width=3)
    d.ellipse([18, 18, 46, 46], fill=(20, 83, 45, 255), outline=(34, 197, 94, 255), width=3)
    return img


class TrayController:
    """Saatin yanindaki sistem tepsisi simgesini ve sag tik menusunu yonetir."""

    def __init__(
        self,
        on_toggle_window: Callable[[], None],
        on_fullscreen: Callable[[], None],
        on_snapshot: Callable[[], None],
        on_quit: Callable[[], None],
    ) -> None:
        self._on_toggle_window = on_toggle_window
        self._on_fullscreen = on_fullscreen
        self._on_snapshot = on_snapshot
        self._on_quit = on_quit
        self._icon = None

    def start(self) -> bool:
        try:
            import pystray
        except ImportError:
            return False

        menu = pystray.Menu(
            pystray.MenuItem("Goster / Gizle", lambda _icon, _item: self._on_toggle_window(), default=True),
            pystray.MenuItem("Tam Ekran", lambda _icon, _item: self._on_fullscreen()),
            pystray.MenuItem("Kareyi Kaydet", lambda _icon, _item: self._on_snapshot()),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem("Cikis", lambda _icon, _item: self._on_quit()),
        )
        self._icon = pystray.Icon("BambuCam", _load_tray_image(), "BambuCam — HaYTooL", menu)
        self._icon.run_detached()
        return True

    def stop(self) -> None:
        if self._icon is not None:
            try:
                self._icon.stop()
            except Exception:  # noqa: BLE001
                pass
            self._icon = None

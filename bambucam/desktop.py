"""Yerel masaustu penceresi (Windows Edge WebView2 / pywebview).

CMD penceresi ve dis tarayici olmadan kamera yayinini dogrudan uygulama
penceresi icinde gosterir. pywebview kurulu degilse None/False donerek
tarayici moduna zarifce geri doner.
"""

from __future__ import annotations

import sys


def is_desktop_available() -> bool:
    try:
        import webview  # noqa: F401
    except ImportError:
        return False
    return True


def open_desktop_window(url: str, title: str = "BambuCam — HaYTooL") -> bool:
    """Yerel pencereyi acar ve pencere kapanana kadar bloklar."""
    try:
        import webview
    except ImportError:
        return False

    webview.create_window(
        title=title,
        url=url,
        width=1060,
        height=700,
        min_size=(640, 420),
        background_color="#0d1014",
        text_select=False,
    )
    gui = "edgechromium" if sys.platform == "win32" else None
    webview.start(gui=gui)
    return True

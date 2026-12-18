"""BambuCam-HaYTooL — Moduler Bambu Lab kamera izleyici paketi."""

from __future__ import annotations

import sys
from pathlib import Path

__version__ = "1.0.0"

if getattr(sys, "frozen", False):
    APP_DIR = Path(sys.executable).resolve().parent
    _BASE = Path(getattr(sys, "_MEIPASS", APP_DIR)) / "bambucam"
else:
    APP_DIR = Path(__file__).resolve().parent.parent
    _BASE = Path(__file__).resolve().parent

WEB_DIR = _BASE / "web"
ASSETS_DIR = _BASE / "assets"

__all__ = ["__version__", "APP_DIR", "WEB_DIR", "ASSETS_DIR"]

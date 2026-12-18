"""BambuCam-HaYTooL — Moduler Bambu Lab kamera izleyici paketi."""

from __future__ import annotations

import sys
from pathlib import Path

__version__ = "1.0.0"

if getattr(sys, "frozen", False):
    APP_DIR = Path(sys.executable).resolve().parent
    WEB_DIR = Path(getattr(sys, "_MEIPASS", APP_DIR)) / "bambucam" / "web"
else:
    APP_DIR = Path(__file__).resolve().parent.parent
    WEB_DIR = Path(__file__).resolve().parent / "web"

__all__ = ["__version__", "APP_DIR", "WEB_DIR"]

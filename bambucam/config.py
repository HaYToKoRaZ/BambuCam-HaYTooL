"""Yapilandirma (config.json) ve BambuStudio.conf salt okunur erisim kodu tespiti."""

from __future__ import annotations

import json
import os
import re
import sys
from pathlib import Path

from . import APP_DIR
from .protocol import CAMERA_PORT

DEFAULT_CONFIG = {
    "ip": "",
    "serial": "",
    "access_code": "",
    "port": CAMERA_PORT,
    "http_port": 8765,
    "bind": "127.0.0.1",
    "fps": 5,
}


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
    """Bambu Studio ayar dosyasinin olasi yerleri (yalnizca salt okunur)."""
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
        match = re.search(r'"access_code"\s*:\s*\{([^}]*)\}', text, re.S)
        if not match:
            continue
        entries = {
            k: v
            for k, v in re.findall(r'"([^"]+)"\s*:\s*"([^"]*)"', match.group(1))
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

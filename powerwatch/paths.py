"""Filesystem locations used by PowerWatch."""

from __future__ import annotations

import os
import sys
from pathlib import Path

from . import APP_NAME


def resource_path(relative: str) -> Path:
    """Path to a bundled resource, both in development and inside a PyInstaller build."""
    base = getattr(sys, "_MEIPASS", None)
    root = Path(base) if base else Path(__file__).resolve().parent.parent
    return root / relative


def data_dir() -> Path:
    """Per-user folder for settings and history (created on demand)."""
    if sys.platform == "win32":
        base = Path(os.environ.get("APPDATA") or Path.home() / "AppData" / "Roaming")
    elif sys.platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    else:
        base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    folder = base / APP_NAME
    folder.mkdir(parents=True, exist_ok=True)
    return folder


def config_file() -> Path:
    return data_dir() / "settings.json"


def default_history_file() -> Path:
    return data_dir() / "history.csv"

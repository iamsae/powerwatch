"""Start PowerWatch automatically at login (Windows, macOS, Linux)."""

from __future__ import annotations

import os
import plistlib
import subprocess
import sys
from pathlib import Path

from . import APP_NAME

_RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
_MAC_LABEL = "com.powerwatch.app"


def launch_command() -> list[str]:
    """The command that starts this app, minimized to the tray."""
    appimage = os.environ.get("APPIMAGE")
    if appimage:
        return [appimage, "--minimized"]
    if getattr(sys, "frozen", False):
        return [sys.executable, "--minimized"]
    script = Path(__file__).resolve().parent.parent / "run.py"
    return [sys.executable, str(script), "--minimized"]


def _mac_plist() -> Path:
    return Path.home() / "Library" / "LaunchAgents" / f"{_MAC_LABEL}.plist"


def _linux_desktop() -> Path:
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    return base / "autostart" / "powerwatch.desktop"


def is_enabled() -> bool:
    if sys.platform == "win32":
        import winreg

        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, _RUN_KEY) as key:
                winreg.QueryValueEx(key, APP_NAME)
            return True
        except OSError:
            return False
    if sys.platform == "darwin":
        return _mac_plist().exists()
    return _linux_desktop().exists()


def set_enabled(enabled: bool) -> None:
    command = launch_command()
    if sys.platform == "win32":
        import winreg

        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, _RUN_KEY) as key:
            if enabled:
                winreg.SetValueEx(key, APP_NAME, 0, winreg.REG_SZ, subprocess.list2cmdline(command))
            else:
                try:
                    winreg.DeleteValue(key, APP_NAME)
                except FileNotFoundError:
                    pass
    elif sys.platform == "darwin":
        path = _mac_plist()
        if enabled:
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("wb") as file:
                plistlib.dump({"Label": _MAC_LABEL, "ProgramArguments": command, "RunAtLoad": True}, file)
        else:
            path.unlink(missing_ok=True)
    else:
        path = _linux_desktop()
        if enabled:
            path.parent.mkdir(parents=True, exist_ok=True)
            exec_line = " ".join('"{}"'.format(part.replace('"', '\\"')) for part in command)
            path.write_text(
                "[Desktop Entry]\nType=Application\nName=PowerWatch\n"
                f"Exec={exec_line}\nX-GNOME-Autostart-enabled=true\nTerminal=false\n",
                encoding="utf-8",
            )
        else:
            path.unlink(missing_ok=True)

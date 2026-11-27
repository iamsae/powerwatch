"""Application entry point."""

from __future__ import annotations

import sys

from PySide6.QtCore import QLockFile
from PySide6.QtWidgets import QApplication, QMessageBox

from . import APP_NAME, config
from .paths import data_dir
from .ui import MainWindow, app_icon


def main(argv: list[str] | None = None) -> int:
    argv = list(sys.argv if argv is None else argv)
    minimized = "--minimized" in argv
    app = QApplication([a for a in argv if a != "--minimized"])
    app.setApplicationName(APP_NAME)
    app.setWindowIcon(app_icon())
    app.setQuitOnLastWindowClosed(False)

    # Only one copy at a time.
    lock = QLockFile(str(data_dir() / "powerwatch.lock"))
    lock.setStaleLockTime(0)
    if not lock.tryLock(100):
        QMessageBox.information(None, APP_NAME, "PowerWatch is already running (check the system tray).")
        return 0

    settings = config.load()
    window = MainWindow(settings, start_hidden=minimized or settings.start_minimized)
    code = app.exec()
    lock.unlock()
    del window
    return code


if __name__ == "__main__":
    raise SystemExit(main())

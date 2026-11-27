"""Background sampling thread so the window never blocks on battery queries."""

from __future__ import annotations

import threading
from pathlib import Path

from PySide6.QtCore import QObject, Signal

from .config import Settings
from .history import append_csv
from .sampler import Sampler, Snapshot


class SamplerThread(QObject):
    snapshot = Signal(object)  # Snapshot
    failed = Signal(str)

    def __init__(self, settings: Settings) -> None:
        super().__init__()
        self._settings = settings
        self._stop = threading.Event()
        self._wake = threading.Event()
        self._thread = threading.Thread(target=self._run, name="powerwatch-sampler", daemon=True)

    def start(self) -> None:
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        self._wake.set()
        self._thread.join(timeout=3)

    def update_settings(self, settings: Settings) -> None:
        self._settings = settings
        self._wake.set()  # re-sample promptly with the new settings

    def _run(self) -> None:
        sampler = Sampler()
        while not self._stop.is_set():
            settings = self._settings
            try:
                snap: Snapshot = sampler.sample(settings.system_reserve, settings.group_by_app)
                self.snapshot.emit(snap)
                if settings.log_enabled:
                    append_csv(Path(settings.log_path), snap, settings.top)
            except Exception as error:  # keep monitoring even if one cycle fails
                self.failed.emit(str(error))
            self._wake.wait(settings.interval)
            self._wake.clear()

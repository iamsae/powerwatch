"""User settings, stored as JSON in the per-user data folder."""

from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass, fields

from .paths import config_file, default_history_file

INTERVALS = (1.0, 2.0, 3.0, 5.0, 10.0)


@dataclass
class Settings:
    interval: float = 3.0
    top: int = 12
    system_reserve: int = 40
    group_by_app: bool = True
    log_enabled: bool = False
    log_path: str = ""
    start_with_os: bool = False
    start_minimized: bool = False
    close_to_tray: bool = True

    def sanitized(self) -> "Settings":
        s = Settings(**asdict(self))
        s.interval = min(INTERVALS, key=lambda value: abs(value - float(s.interval)))
        s.top = max(1, min(100, int(s.top)))
        s.system_reserve = max(0, min(95, int(s.system_reserve)))
        s.log_path = str(s.log_path or default_history_file())
        return s


def load() -> Settings:
    settings = Settings()
    try:
        raw = json.loads(config_file().read_text(encoding="utf-8"))
        for field in fields(Settings):
            if field.name not in raw:
                continue
            value = raw[field.name]
            current = getattr(settings, field.name)
            if isinstance(current, bool) and isinstance(value, bool):
                setattr(settings, field.name, value)
            elif isinstance(current, (int, float)) and not isinstance(current, bool) \
                    and isinstance(value, (int, float)) and not isinstance(value, bool):
                setattr(settings, field.name, type(current)(value))
            elif isinstance(current, str) and isinstance(value, str):
                setattr(settings, field.name, value)
    except (OSError, ValueError, TypeError):
        pass
    return settings.sanitized()


def save(settings: Settings) -> None:
    path = config_file()
    temp = path.with_suffix(".tmp")
    temp.write_text(json.dumps(asdict(settings), indent=2), encoding="utf-8")
    os.replace(temp, path)

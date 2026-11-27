"""CSV history logging."""

from __future__ import annotations

import csv
from pathlib import Path

from .sampler import Snapshot

FIELDS = (
    "timestamp",
    "battery_watts",
    "battery_percent",
    "app",
    "processes",
    "cpu_percent",
    "estimated_watts",
    "ram_mb",
)


def append_csv(path: Path, snapshot: Snapshot, top: int) -> None:
    new_file = not path.exists() or path.stat().st_size == 0
    path.parent.mkdir(parents=True, exist_ok=True)
    stamp = snapshot.time.isoformat(timespec="seconds")
    battery = snapshot.battery
    with path.open("a", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=FIELDS)
        if new_file:
            writer.writeheader()
        for row in snapshot.rows[:top]:
            writer.writerow(
                {
                    "timestamp": stamp,
                    "battery_watts": battery.watts,
                    "battery_percent": battery.percent,
                    "app": row.name,
                    "processes": row.count,
                    "cpu_percent": round(row.cpu, 2),
                    "estimated_watts": None if row.watts is None else round(row.watts, 3),
                    "ram_mb": round(row.memory, 1),
                }
            )

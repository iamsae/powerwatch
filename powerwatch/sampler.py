"""Process sampling and power estimation (no Qt dependency)."""

from __future__ import annotations

import time
from dataclasses import dataclass
from datetime import datetime
from typing import Optional

import psutil

from .sensors import BatteryReading, get_battery

BATTERY_CACHE_SECONDS = 2.5
MIN_ACTIVE_CPU = 0.02  # raw per-core percent below which a process is ignored


@dataclass
class Row:
    name: str
    count: int  # number of processes represented by this row
    pid: Optional[int]  # set only when processes are not grouped
    cpu: float  # percent of total CPU capacity
    memory: float  # MB (resident set size)
    watts: Optional[float] = None


@dataclass
class Snapshot:
    time: datetime
    battery: BatteryReading
    rows: list[Row]  # every active process/app, strongest first


class Sampler:
    def __init__(self) -> None:
        self._cores = psutil.cpu_count() or 1
        self._battery: Optional[BatteryReading] = None
        self._battery_at = 0.0
        # Prime psutil's non-blocking CPU sampler.
        for process in psutil.process_iter():
            try:
                process.cpu_percent(None)
            except psutil.Error:
                pass

    def battery(self) -> BatteryReading:
        now = time.monotonic()
        if self._battery is None or now - self._battery_at >= BATTERY_CACHE_SECONDS:
            self._battery = get_battery()
            self._battery_at = now
        return self._battery

    def sample(self, system_reserve: float = 40.0, group: bool = True) -> Snapshot:
        battery = self.battery()
        merged: dict[object, Row] = {}
        for process in psutil.process_iter(["pid", "name", "memory_info"]):
            try:
                cpu = process.cpu_percent(None)
                info = process.info
                pid = info["pid"]
                name = info["name"] or "unknown"
                if pid == 0 or name == "System Idle Process" or cpu <= MIN_ACTIVE_CPU:
                    continue
                memory_info = info["memory_info"]
                memory = memory_info.rss / 1_048_576 if memory_info else 0.0
            except psutil.Error:
                continue

            display = name[:-4] if name.lower().endswith(".exe") else name
            key: object = display.lower() if group else pid
            row = merged.get(key)
            if row is None:
                merged[key] = Row(display, 1, None if group else pid, cpu / self._cores, memory)
            else:
                row.count += 1
                row.cpu += cpu / self._cores
                row.memory += memory

        rows = list(merged.values())
        total_cpu = sum(row.cpu for row in rows)
        if battery.watts is not None and total_cpu:
            budget = battery.watts * (1 - system_reserve / 100)
            for row in rows:
                row.watts = budget * row.cpu / total_cpu
        rows.sort(key=lambda row: (row.watts or 0.0, row.cpu), reverse=True)
        return Snapshot(datetime.now(), battery, rows)

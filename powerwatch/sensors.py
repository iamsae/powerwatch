"""Battery sensors for Windows, Linux and macOS (no Qt dependency)."""

from __future__ import annotations

import platform
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Optional

import psutil

# Keep PowerShell from flashing a console window when launched from the GUI exe.
_NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0) if sys.platform == "win32" else 0


@dataclass
class BatteryReading:
    watts: Optional[float]
    percent: Optional[float]
    on_battery: bool
    source: str
    present: bool = True


def run_text(command: list[str]) -> str:
    try:
        return subprocess.check_output(
            command,
            text=True,
            stderr=subprocess.DEVNULL,
            timeout=5,
            creationflags=_NO_WINDOW,
        )
    except (OSError, subprocess.SubprocessError):
        return ""


def psutil_battery(source: str) -> BatteryReading:
    try:
        battery = psutil.sensors_battery()
    except Exception:  # some platforms raise instead of returning None
        battery = None
    if not battery:
        return BatteryReading(None, None, False, source, present=False)
    return BatteryReading(None, battery.percent, not battery.power_plugged, source)


def windows_battery() -> BatteryReading:
    base = psutil_battery("Windows battery sensor")
    if not base.present or not base.on_battery:
        return base
    # BatteryStatus exposes an instantaneous discharge rate in milliwatts on most laptops.
    script = (
        "$b = Get-CimInstance -Namespace root\\wmi -ClassName BatteryStatus "
        "-ErrorAction SilentlyContinue | Where-Object {$_.Active}; "
        "$r = ($b | Where-Object {$_.Discharging -and $_.DischargeRate -gt 0} "
        "| Measure-Object DischargeRate -Sum).Sum; "
        "if ($r) { [string]$r } else { '' }"
    )
    output = run_text(["powershell", "-NoProfile", "-NonInteractive", "-Command", script]).strip()
    try:
        base.watts = float(output) / 1000 if output else None
    except ValueError:
        base.watts = None
    return base


def linux_battery() -> BatteryReading:
    batteries = sorted(Path("/sys/class/power_supply").glob("BAT*"))
    if not batteries:
        return BatteryReading(None, None, False, "no battery found", present=False)

    def read_number(path: Path) -> Optional[float]:
        try:
            return float(path.read_text().strip())
        except (OSError, ValueError):
            return None

    watts = 0.0
    has_rate = False
    percentages: list[float] = []
    on_battery = False
    for battery in batteries:
        try:
            status = (battery / "status").read_text().strip().lower()
        except OSError:
            status = ""
        on_battery |= status == "discharging"
        capacity = read_number(battery / "capacity")
        if capacity is not None:
            percentages.append(capacity)
        rate = read_number(battery / "power_now")  # microwatts
        if rate is None:
            current = read_number(battery / "current_now")  # microamps
            voltage = read_number(battery / "voltage_now")  # microvolts
            rate = current * voltage / 1_000_000 if current is not None and voltage is not None else None
        if rate is not None:
            watts += abs(rate) / 1_000_000
            has_rate = True
    return BatteryReading(
        watts if has_rate and on_battery else None,
        sum(percentages) / len(percentages) if percentages else None,
        on_battery,
        "Linux sysfs",
    )


def mac_battery() -> BatteryReading:
    # ioreg gives current in mA and voltage in mV; current is negative while discharging.
    output = run_text(["ioreg", "-r", "-n", "AppleSmartBattery", "-w", "0"])
    if not output:
        return psutil_battery("macOS fallback")

    def value(name: str) -> Optional[float]:
        match = re.search(rf'"{re.escape(name)}"\s*=\s*(-?\d+)', output)
        if not match:
            return None
        number = int(match.group(1))
        if number >= 2**63:  # Apple Silicon reports negative values as unsigned 64-bit
            number -= 2**64
        return float(number)

    current, voltage = value("Amperage"), value("Voltage")
    capacity, maximum = value("CurrentCapacity"), value("MaxCapacity")
    watts = abs(current * voltage) / 1_000_000 if current is not None and voltage and current < 0 else None
    percent = capacity / maximum * 100 if capacity is not None and maximum else None
    if percent is None or watts is None:
        fallback = psutil_battery("macOS battery sensor")
        return BatteryReading(watts, percent if percent is not None else fallback.percent,
                              fallback.on_battery or watts is not None, "macOS battery sensor", fallback.present)
    return BatteryReading(watts, percent, True, "macOS battery sensor")


def get_battery() -> BatteryReading:
    system = platform.system()
    try:
        if system == "Windows":
            return windows_battery()
        if system == "Linux":
            return linux_battery()
        if system == "Darwin":
            return mac_battery()
    except Exception:
        pass
    return psutil_battery(f"{system} fallback")

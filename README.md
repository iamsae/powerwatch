# PowerWatch

A small, native power and process monitor for Windows, Linux and macOS, written in Rust.
It ships as a single ~5 MB executable with no runtime to install.

## What it does

| | |
|---|---|
| **Basic window** | The programs using the most power or CPU, grouped by program, with a search box and a **Kill Program** button. |
| **Advanced window** | Opened from Basic (or the tray menu). Three tabs: **Processes**, **Power**, **Settings**. |
| **Processes tab** | Every process with PID, CPU %, RAM, estimated watts, uptime, status. Filters for name/PID, minimum CPU %, minimum RAM, minimum watts. Click headers to sort. Optional "Group by program". **Kill Program** per row or for the selected row. |
| **Power tab** | Watts for CPU, RAM and each GPU, marked *measured* or *estimated*. A GPU selector (All / GPU 0 / GPU 1 ...) and a history graph. |
| **Settings tab** | Window refresh rate, tray refresh rate, tray on/off, GPU in tray, system reserve %, theme, start in tray. |
| **Tray icon** | The icon itself shows the live wattage (green under 15 W, amber under 35 W, red above). Left-click opens Basic, right-click for the menu. On macOS the number also appears in the menu bar. |

Kill Program ends the process immediately with no confirmation (like End Task). On a program row it ends every process of that name.

## Where the numbers come from

* **Battery draw** (Windows, Linux, macOS): whole-system watts while on battery.
* **GPU watts**: NVIDIA GPUs through NVML (loaded at runtime; the app runs fine without it). AMD and Intel GPUs are not read yet.
* **CPU / RAM watts**: Linux RAPL energy counters when readable (they are root-only on many kernels). Otherwise CPU is estimated from battery draw and RAM from installed and used memory.
* **Per-program watts** are always an estimate: measured draw, minus the system reserve, split by CPU share. No OS exposes true per-process watts.
* When plugged in with no sensor, the tray shows the sum of whatever is measured (CPU counter + GPUs), or `--`.

## Why it is light

* Native code, no garbage collector, no embedded browser. OpenGL rendering via egui (immediate mode).
* One sampler thread that sleeps on a condition variable. It only runs when something needs data.
* **Windows closed, tray wattage off**: the sampler is fully blocked and nothing wakes. (Verified by a test that watches the thread's CPU ticks.)
* **Windows closed, tray wattage on**: one battery/power sensor read per tray refresh. No process scan, no GPU query on battery, process tables freed.
* **Window open**: the UI only redraws when a new sample arrives. It never polls.

## Build

```
cargo build --release          # binary in target/release/powerwatch
cargo test
```

Linux build needs: `libgtk-3-dev libayatana-appindicator3-dev libxkbcommon-dev`.
Linux runtime needs GTK 3 and an AppIndicator-capable desktop (GNOME needs the AppIndicator extension).

GitHub Actions (`.github/workflows/build.yml`) builds and tests on all three systems and uploads the executables.

## Options

`powerwatch --advanced` opens the Advanced window at start (`--advanced=power`, `--advanced=settings` pick a tab).
Settings are stored as JSON in the OS config folder under `PowerWatch/settings.json`.

## Not yet verified

Developed and tested on Linux (unit tests, runtime tests, and a run under a virtual display). The Windows and macOS code paths have not been compiled or run yet; the CI workflow is there to do that on real runners.

# PowerWatch

Desktop app that shows your laptop's live battery draw and estimates which apps are using it.
Windows, macOS and Linux. Built with PySide6 (Qt) and psutil.


## Build locally
- Windows: `packaging\windows\build.bat` (needs Python 3.10+ and Inno Setup 6)
- macOS:   `./packaging/macos/build_dmg.sh`
- Linux:   `./packaging/linux/build_appimage.sh`
- Run from source: `pip install -r requirements.txt` then `python run.py`

## Notes
- Live wattage needs a laptop that reports discharge rate and must be unplugged. Otherwise the app
  still lists CPU and memory per app and explains why power is unavailable.
- Per-app watts are estimates: battery draw x (1 - system reserve) split by each app's CPU share.
- The Windows and macOS builds are unsigned, so SmartScreen / Gatekeeper may warn on first launch.
- The macOS build from GitHub's `macos-latest` runner is Apple Silicon (arm64).
- Settings live in `%APPDATA%\PowerWatch` (Windows), `~/Library/Application Support/PowerWatch` (macOS),
  `~/.config/PowerWatch` (Linux).

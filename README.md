# PowerWatch

Desktop app that shows your laptop's live battery draw and estimates which apps are using it.
Windows, macOS and Linux. Built with PySide6 (Qt) and psutil.

## Get the installers (GitHub Actions)

1. Create a GitHub repository and push this folder to it.
2. Open the **Actions** tab, pick **Build installers**, and wait for it to finish (or push a tag like `v1.0.0` to also publish a Release).
3. Download from the run's **Artifacts**:
   - `PowerWatch-Windows` -> `PowerWatch-Setup.exe`
   - `PowerWatch-macOS`   -> `PowerWatch.dmg`
   - `PowerWatch-Linux`   -> `PowerWatch-x86_64.AppImage`

### Windows installer behaviour
Double-click `PowerWatch-Setup.exe` and it starts installing straight away: no welcome, folder or
"ready" pages, no admin prompt (installs for the current user), no finish page. It creates Start Menu
and desktop shortcuts, registers an uninstaller, and launches PowerWatch when done.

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

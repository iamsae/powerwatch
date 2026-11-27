#!/usr/bin/env bash
# Builds dist/PowerWatch-x86_64.AppImage
set -euo pipefail
cd "$(dirname "$0")/../.."
python -m pip install -r requirements.txt pyinstaller pillow
python packaging/make_icons.py
pyinstaller --noconfirm --clean PowerWatch.spec

APPDIR=build/PowerWatch.AppDir
rm -rf "$APPDIR" && mkdir -p "$APPDIR/usr/bin"
cp -R dist/PowerWatch/. "$APPDIR/usr/bin/"
cp assets/powerwatch.png "$APPDIR/powerwatch.png"
cp packaging/linux/powerwatch.desktop "$APPDIR/powerwatch.desktop"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/PowerWatch" "$@"
RUN
chmod +x "$APPDIR/AppRun"

TOOL=build/appimagetool
if [ ! -x "$TOOL" ]; then
  curl -fL -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" dist/PowerWatch-x86_64.AppImage
echo "Built dist/PowerWatch-x86_64.AppImage"

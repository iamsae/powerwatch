#!/usr/bin/env bash
# Builds dist/PowerWatch.app (via PyInstaller) and wraps it into dist/PowerWatch.dmg
set -euo pipefail
cd "$(dirname "$0")/../.."
python -m pip install -r requirements.txt pyinstaller pillow
python packaging/make_icons.py
pyinstaller --noconfirm --clean PowerWatch.spec
STAGE=$(mktemp -d)
cp -R dist/PowerWatch.app "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f dist/PowerWatch.dmg
hdiutil create -volname "PowerWatch" -srcfolder "$STAGE" -ov -format UDZO dist/PowerWatch.dmg
echo "Built dist/PowerWatch.dmg"

# PyInstaller spec - builds a windowed one-folder app on Windows, macOS and Linux.
import sys

is_win = sys.platform == "win32"
is_mac = sys.platform == "darwin"

a = Analysis(
    ["run.py"],
    pathex=["."],
    datas=[("assets/powerwatch.png", "assets")],
    excludes=[
        "tkinter", "PySide6.QtWebEngineCore", "PySide6.QtWebEngineWidgets", "PySide6.Qt3DCore",
        "PySide6.QtQml", "PySide6.QtQuick", "PySide6.QtMultimedia", "PySide6.QtSql",
        "PySide6.QtNetwork", "PySide6.QtPdf", "PySide6.QtCharts", "PySide6.QtDataVisualization",
    ],
)
pyz = PYZ(a.pure)
exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="PowerWatch",
    console=False,
    icon="assets/powerwatch.ico" if is_win else ("assets/powerwatch.icns" if is_mac else None),
)
coll = COLLECT(exe, a.binaries, a.datas, name="PowerWatch")

if is_mac:
    app = BUNDLE(
        coll,
        name="PowerWatch.app",
        icon="assets/powerwatch.icns",
        bundle_identifier="com.powerwatch.app",
        info_plist={"CFBundleShortVersionString": "1.0.0", "NSHighResolutionCapable": True},
    )

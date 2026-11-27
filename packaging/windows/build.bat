@echo off
rem Builds dist\PowerWatch-Setup.exe on Windows (needs Python 3.10+ and Inno Setup 6).
setlocal
cd /d "%~dp0\..\.."
python -m pip install -r requirements.txt pyinstaller pillow || exit /b 1
python packaging\make_icons.py || exit /b 1
pyinstaller --noconfirm --clean PowerWatch.spec || exit /b 1
set ISCC="%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not exist %ISCC% set ISCC="%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not exist %ISCC% (echo Inno Setup 6 not found. Install it from https://jrsoftware.org/isinfo.php & exit /b 1)
%ISCC% packaging\windows\PowerWatch.iss || exit /b 1
echo Built dist\PowerWatch-Setup.exe

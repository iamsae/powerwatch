; Inno Setup script for PowerWatch.
; The installer starts copying files the moment it is launched: no welcome, folder,
; Start Menu or ready pages, no admin prompt (per-user install), and no finish page.
; The app is launched automatically when installation completes.

#define AppName "PowerWatch"
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{6B0F7C1E-3A52-4E7B-9D0A-5C2D8E41F7A9}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=PowerWatch
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
UninstallDisplayIcon={app}\PowerWatch.exe
SetupIconFile=..\..\assets\powerwatch.ico
OutputDir=..\..\dist
OutputBaseFilename=PowerWatch-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible

; --- install immediately, no questions ---
PrivilegesRequired=lowest
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableReadyMemo=yes
DisableFinishedPage=yes
DisableStartupPrompt=yes
; Close a running copy during upgrades and restart it afterwards.
CloseApplications=yes
RestartApplications=no

[Files]
Source: "..\..\dist\PowerWatch\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\PowerWatch.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\PowerWatch.exe"

[Run]
; No "postinstall" flag, so this runs automatically instead of showing a checkbox.
Filename: "{app}\PowerWatch.exe"; Description: "Launch {#AppName}"; Flags: nowait skipifsilent

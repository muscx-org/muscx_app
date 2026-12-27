; Compile the verified portable payload; do not harvest the development checkout.
#ifndef AppVersion
  #error AppVersion is required
#endif
#ifndef PayloadDir
  #error PayloadDir is required
#endif
#ifndef OutputDirectory
  #error OutputDirectory is required
#endif
#ifndef ProjectRoot
  #error ProjectRoot is required
#endif

[Setup]
AppId={{E27504CB-7386-46AC-BF92-8C75161941FD}
AppName=Muscx
AppVersion={#AppVersion}
AppPublisher=Muscx contributors
AppPublisherURL=https://github.com/muscx-org/muscx_app
AppSupportURL=https://github.com/muscx-org/muscx_app/issues
DefaultDirName={localappdata}\Programs\Muscx
DefaultGroupName=Muscx
DisableProgramGroupPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
MinVersion=10.0
WizardStyle=modern
SetupArchitecture=x64
SetupIconFile={#ProjectRoot}\crates\muscx-desktop\assets\muscx.ico
UninstallDisplayIcon={app}\muscx_app.exe
OutputDir={#OutputDirectory}
OutputBaseFilename=muscx-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
UsePreviousAppDir=yes
DisableWelcomePage=no
LicenseFile={#PayloadDir}\LICENSE
InfoBeforeFile={#ProjectRoot}\packaging\installer-notice.txt

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; Flags: unchecked

[Files]
Source: "{#PayloadDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Muscx"; Filename: "{app}\muscx_app.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Muscx"; Filename: "{app}\muscx_app.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\muscx_app.exe"; Description: "Launch Muscx"; Flags: nowait postinstall skipifsilent unchecked

; No AppData/credential removal or wildcard uninstall deletion is performed.

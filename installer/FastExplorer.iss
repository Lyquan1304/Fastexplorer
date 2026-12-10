; Inno Setup script. Build: ISCC /DAppVersion=0.45.0 installer\FastExplorer.iss
#ifndef AppVersion
  #define AppVersion "0.45.0"
#endif

[Setup]
AppId={{8D1E6A52-3F7B-4C90-9B34-FA57E0C0A1D2}
AppName=FastExplorer
AppVersion={#AppVersion}
AppPublisher=FastExplorer
DefaultDirName={autopf}\FastExplorer
DefaultGroupName=FastExplorer
OutputDir=..\dist-installer
OutputBaseFilename=FastExplorer-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\fastexplorer.exe
SetupIconFile=..\assets\icon.ico

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Tạo biểu tượng trên màn hình nền"; Flags: unchecked

[Files]
Source: "..\target\release\fastexplorer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\FastExplorer"; Filename: "{app}\fastexplorer.exe"
Name: "{autodesktop}\FastExplorer"; Filename: "{app}\fastexplorer.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\fastexplorer.exe"; Description: "Chạy FastExplorer"; Flags: nowait postinstall skipifsilent

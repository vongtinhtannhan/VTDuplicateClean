#define MyAppName "VT Duplicate Clean"
#define MyAppVersion "1.3.1"
#define MyAppPublisher "Vong Tinh Tan Nhan - VPP Dang Ngoan"
#define MyAppURL "http://vppdangngoan.shop"
#define MyAppExeName "vt_duplicate_clean.exe"

[Setup]
AppId={{8D6B4F21-7F9A-4E2A-9B3C-6E1A5C8D4F11}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=VT_Duplicate_Clean_Setup_v{#MyAppVersion}
SetupIconFile=..\assets\duplicate-finder.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "contextmenu"; Description: "Add 'Scan with VT Duplicate Clean' to Windows Explorer folder context menu"; GroupDescription: "Windows Explorer Integration"

[Registry]
Root: HKCU; Subkey: "Software\Classes\Directory\shell\VTDuplicateClean"; ValueType: string; ValueName: ""; ValueData: "Scan with {#MyAppName}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\VTDuplicateClean"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\assets\duplicate-finder.ico"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\shell\VTDuplicateClean\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" --open-folder ""%1"""; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\VTDuplicateClean"; ValueType: string; ValueName: ""; ValueData: "Scan with {#MyAppName}"; Flags: uninsdeletekey; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\VTDuplicateClean"; ValueType: string; ValueName: "Icon"; ValueData: "{app}\assets\duplicate-finder.ico"; Tasks: contextmenu
Root: HKCU; Subkey: "Software\Classes\Directory\Background\shell\VTDuplicateClean\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" --open-folder ""%V"""; Tasks: contextmenu

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\huong-dan.html"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\assets\duplicate-finder.ico"; DestDir: "{app}\assets"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\duplicate-finder.ico"
Name: "{group}\Huong dan su dung (HTML)"; Filename: "{app}\docs\huong-dan.html"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\duplicate-finder.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

#define Name "VibeNote"
#define Page "https://github.com/Henny263462/vibenote"
#define Base Pos("-", Version) > 0 ? Copy(Version, 1, Pos("-", Version) - 1) : Version

[Setup]
AppId={{7B1F0C52-5E0B-4E57-9B0C-2D5A3C1E9F46}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name}
AppPublisher={#Name}
AppPublisherURL={#Page}
AppSupportURL={#Page}/issues
VersionInfoVersion={#Base}
DefaultDirName={autopf}\{#Name}
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile=..\crates\app\assets\vibenote.ico
UninstallDisplayIcon={app}\VibeNote.exe
UninstallDisplayName={#Name}
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
OutputDir={#Ship}
OutputBaseFilename=VibeNote-Setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desk"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Ship}\VibeNote.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Ship}\Licenses.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\VibeNote.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\VibeNote.exe"; Tasks: desk

[Run]
Filename: "{app}\VibeNote.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\VibeNote"; Flags: dontcreatekey uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\vibenote"; Flags: dontcreatekey uninsdeletekey

[UninstallDelete]
Type: files; Name: "{app}\VibeNote.exe.old-*"
Type: files; Name: "{app}\VibeNote.exe.new-*"

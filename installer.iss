; Scene Sketches installer (Inno Setup)
; AppVersion is passed in by the build: iscc /DAppVersion=0.1.0 installer.iss

[Setup]
; Keep this AppId the same in every version, so updates replace the old install
AppId={{EE7E1BE2-A23E-4153-9768-687AA6F254A8}
AppName=Scene Sketches
AppVersion={#AppVersion}
DefaultDirName={autopf}\Scene Sketches
DisableProgramGroupPage=yes
; Installs for the current user only, so no administrator password is needed
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=dist
OutputBaseFilename=SceneSketches-v{#AppVersion}-setup
UninstallDisplayIcon={app}\scene-sketches.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "target\release\scene-sketches.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Scene Sketches"; Filename: "{app}\scene-sketches.exe"
Name: "{autodesktop}\Scene Sketches"; Filename: "{app}\scene-sketches.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\scene-sketches.exe"; Description: "Open Scene Sketches"; Flags: nowait postinstall skipifsilent

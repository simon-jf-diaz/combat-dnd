; Compilation : iscc /DVersion=0.1.0 packaging\windows.iss
#ifndef Version
  #error Version manquante
#endif

[Setup]
; Identifiant permanent : ne pas changer, il sert aux mises à jour.
AppId={{8D0B6E57-3C1F-4E0A-9C55-6B1D2F7A9E34}
AppName=Combat D&D
AppVersion={#Version}
AppPublisher=simon-jf-diaz
AppPublisherURL=https://github.com/simon-jf-diaz/combat-dnd
DefaultDirName={autopf}\Combat DnD
DisableProgramGroupPage=yes
; Installation pour l'utilisateur seul, sans droits administrateur.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\combat-dnd.exe
OutputDir=..\dist
OutputBaseFilename=combat-dnd-{#Version}-windows-installeur
WizardStyle=modern

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\combat.exe"; DestDir: "{app}"; DestName: "combat-dnd.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Combat D&D"; Filename: "{app}\combat-dnd.exe"
Name: "{autodesktop}\Combat D&D"; Filename: "{app}\combat-dnd.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\combat-dnd.exe"; Description: "{cm:LaunchProgram,Combat D&D}"; Flags: nowait postinstall skipifsilent

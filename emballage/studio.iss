; Installateur Windows (Inno Setup 6). Pour la personne seule, sans droits administrateur :
; la mise à jour automatique doit pouvoir écrire dans le dossier du programme.
; ISCC /DVersion=1.2.3 emballage\studio.iss  (le programme est dans paquet\Studio)

[Setup]
AppId={{6E0B3C1A-7D4F-4B8E-9A55-2C1F5D8E4A37}
AppName=Studio
AppVersion={#Version}
AppPublisher=Studio
AppPublisherURL=https://ilyan-margueritte.github.io/Studio/
; %LOCALAPPDATA%\Programs\Studio. Les films sont dans %LOCALAPPDATA%\Studio : jamais ici.
DefaultDirName={autopf}\Studio
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SourceDir=..
OutputDir=sortie
OutputBaseFilename=Studio-Installer
SetupIconFile=crates\app\icone\studio.ico
UninstallDisplayIcon={app}\studio.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "bureau"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "paquet\Studio\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Studio"; Filename: "{app}\studio.exe"
Name: "{autodesktop}\Studio"; Filename: "{app}\studio.exe"; Tasks: bureau

[Run]
Filename: "{app}\studio.exe"; Description: "{cm:LaunchProgram,Studio}"; Flags: nowait postinstall skipifsilent

; Ce que les mises à jour automatiques ont ajouté. Rien hors du dossier du programme.
[UninstallDelete]
Type: files; Name: "{app}\*.vieux"
Type: files; Name: "{app}\*.neuf"
Type: filesandordirs; Name: "{app}\outils"
Type: filesandordirs; Name: "{app}\agent"
Type: dirifempty; Name: "{app}"

[Code]
// La classe et le titre ensemble : un dossier nommé « Studio » ouvert porte le même titre.
function FindWindowW(Classe, Titre: String): HWND;
  external 'FindWindowW@user32.dll stdcall uninstallonly';

function InitializeUninstall(): Boolean;
begin
  Result := True;
  while Result and (FindWindowW('RuneWindow', 'Studio') <> 0) do
    Result := SuppressibleMsgBox('Fermez Studio, puis cliquez sur OK.', mbInformation, MB_OKCANCEL, IDCANCEL) = IDOK;
end;

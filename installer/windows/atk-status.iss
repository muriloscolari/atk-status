#ifndef MyAppVersion
  #define MyAppVersion "0.4.2"
#endif

#ifndef MyAppExePath
  #define MyAppExePath "..\..\target\release\atk-status.exe"
#endif

[Setup]
AppId={{8D7B2B14-6E31-4F7D-A2C6-5E812D0F9A11}
AppName=ATK Status
AppVersion={#MyAppVersion}
AppVerName=ATK Status {#MyAppVersion}
AppPublisher=Murilo Scolari
AppPublisherURL=https://github.com/muriloscolari/atk-status
AppSupportURL=https://github.com/muriloscolari/atk-status/issues
AppUpdatesURL=https://github.com/muriloscolari/atk-status/releases
DefaultDirName={autopf}\ATK Status
DefaultGroupName=ATK Status
DisableProgramGroupPage=yes
DisableDirPage=no
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist
OutputBaseFilename=ATK-Status-Setup
SetupIconFile=atk-status.ico
UninstallDisplayIcon={app}\atk-status.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Iniciar ATK Status automaticamente com o Windows"; GroupDescription: "Opções adicionais:"
Name: "desktopicon"; Description: "Criar atalho na Área de Trabalho"; GroupDescription: "Opções adicionais:"; Flags: unchecked

[Files]
Source: "{#MyAppExePath}"; DestDir: "{app}"; DestName: "atk-status.exe"; Flags: ignoreversion
Source: "atk-status.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\ATK Status"; Filename: "{app}\atk-status.exe"; IconFilename: "{app}\atk-status.ico"
Name: "{group}\ATK Status — Configurações"; Filename: "{app}\atk-status.exe"; Parameters: "--settings"; IconFilename: "{app}\atk-status.ico"
Name: "{group}\Desinstalar ATK Status"; Filename: "{uninstallexe}"
Name: "{autodesktop}\ATK Status"; Filename: "{app}\atk-status.exe"; IconFilename: "{app}\atk-status.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AtkStatus"; ValueData: """{app}\atk-status.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\atk-status.exe"; Description: "Iniciar ATK Status agora"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\atk-status.exe"; Flags: nowait skipifnotsilent runasoriginaluser

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  // Ensure any running tray or settings instance closes cleanly before replacing atk-status.exe
  Exec('taskkill.exe', '/F /IM atk-status.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(300);
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    Exec('taskkill.exe', '/F /IM atk-status.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(300);
  end;
end;

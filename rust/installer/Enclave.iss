#ifndef MyAppVersion
  #define MyAppVersion "0.2.0"
#endif

[Setup]
AppId={{8E9E4C4E-6B5E-4F2A-9D8C-3E5A6C8B1F20}
AppName=Enclave
AppVersion={#MyAppVersion}
AppPublisher=GuloLab
DefaultDirName={autopf}\Enclave
DefaultGroupName=Enclave
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/ultra64
SolidCompression=yes
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\src\Enclave\UI\enclave.ico
UninstallDisplayIcon={app}\Enclave.exe
UninstallDisplayName=Enclave
OutputDir=..\publish
OutputBaseFilename=Enclave-{#MyAppVersion}-win-x64-setup
WizardStyle=modern

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "autostart"; Description: "Démarrer avec Windows"; GroupDescription: "Options :"; Flags: unchecked

[Files]
Source: "..\publish\Enclave\Enclave.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\publish\Enclave\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\publish\Enclave\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Enclave"; Filename: "{app}\Enclave.exe"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Enclave"; ValueData: """{app}\Enclave.exe"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\Enclave.exe"; Description: "Lancer Enclave"; Flags: nowait postinstall skipifsilent

[Code]
const
  WM_CLOSE = $0010;

procedure CloseRunningEnclave;
var
  Hwnd: HWND;
  Waited: Integer;
  ResultCode: Integer;
begin
  Hwnd := FindWindowByWindowName('Enclave.Notification');
  if Hwnd <> 0 then
  begin
    PostMessage(Hwnd, WM_CLOSE, 0, 0);
    Waited := 0;
    while (FindWindowByWindowName('Enclave.Notification') <> 0) and (Waited < 5000) do
    begin
      Sleep(100);
      Waited := Waited + 100;
    end;
  end;
  if FindWindowByWindowName('Enclave.Notification') <> 0 then
  begin
    Exec('taskkill.exe', '/IM Enclave.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(1000);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseRunningEnclave;
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  CloseRunningEnclave;
  Result := True;
end;

function ShouldPurgeConfig(): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), '/PURGECONFIG') = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  CfgDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    CfgDir := ExpandConstant('{localappdata}\Enclave');
    if DirExists(CfgDir) then
    begin
      if ShouldPurgeConfig() then
      begin
        DelTree(CfgDir, True, True, True);
      end
      else if not UninstallSilent() then
      begin
        if MsgBox('Supprimer également vos dispositions et réglages Enclave (' + CfgDir + ') ?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        begin
          DelTree(CfgDir, True, True, True);
        end;
      end;
    end;
  end;
end;

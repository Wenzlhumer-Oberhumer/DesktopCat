; Inno Setup 6 Script fuer Desktop Cat (Pure Rust Edition)
#ifndef AppVersion
#define AppVersion "6.6.1"
#endif

[Setup]
AppId={{B42E7A91-8D64-4CE2-A9F7-4DF869D62BC4}}
AppName=Desktop Cat
AppVersion={#AppVersion}
AppPublisher=Nairolf
DefaultDirName={localappdata}\Programs\Mochi
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=DesktopCat-Setup-{#AppVersion}
SetupIconFile=..\assets\mochi.ico
UninstallDisplayIcon={app}\DesktopCat.exe
AppMutex=MochiDesktopPetMutex,MochiSeasonsOnlyMutex
CloseApplications=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
ShowLanguageDialog=no

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "Desktop-Verknüpfung erstellen"
Name: "autostart";   Description: "Desktop Cat mit Windows starten"

[InstallDelete]
; Alte PyQt6/PyInstaller Reste von <=5.x entfernen
Type: filesandordirs; Name: "{app}\_internal"
Type: files; Name: "{app}\Mochi.exe"
Type: files; Name: "{userprograms}\Mochi.lnk"
Type: files; Name: "{userdesktop}\Mochi.lnk"

[Files]
Source: "..\dist\DesktopCat\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
Source: "..\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Desktop Cat"; Filename: "{app}\DesktopCat.exe"
Name: "{userprograms}\Desktop Cat – Saison-Welt"; Filename: "{app}\DesktopCat-SeasonsOnly.exe"
Name: "{userdesktop}\Desktop Cat";  Filename: "{app}\DesktopCat.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; \
  ValueName: "Mochi"; Flags: deletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; \
  ValueName: "Desktop Cat"; ValueData: """{app}\DesktopCat.exe"""; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\DesktopCat.exe"; Description: "Desktop Cat jetzt starten"; Flags: nowait postinstall skipifsilent
Filename: "{app}\DesktopCat.exe"; Flags: nowait; Check: WizardSilent

[UninstallRun]
Filename: "taskkill"; Parameters: "/IM DesktopCat.exe /F"; Flags: runhidden; RunOnceId: "KillDesktopCat"
Filename: "taskkill"; Parameters: "/IM DesktopCat-SeasonsOnly.exe /F"; Flags: runhidden; RunOnceId: "KillDesktopCatSeasons"
Filename: "taskkill"; Parameters: "/IM Mochi.exe /F"; Flags: runhidden; RunOnceId: "KillMochi"
Filename: "{app}\DesktopCat.exe"; Parameters: "--restore-theme"; Flags: runhidden waituntilterminated; RunOnceId: "RestoreTheme"

[Code]
function InitializeSetup(): Boolean;
var
  I, ResultCode: Integer;
begin
  I := 0;
  while (CheckForMutexes('MochiDesktopPetMutex') or CheckForMutexes('MochiSeasonsOnlyMutex')) and (I < 20) do
  begin
    Sleep(500);
    I := I + 1;
  end;
  if (CheckForMutexes('MochiDesktopPetMutex') or CheckForMutexes('MochiSeasonsOnlyMutex')) and WizardSilent then
  begin
    Exec('taskkill.exe', '/IM DesktopCat.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec('taskkill.exe', '/IM DesktopCat-SeasonsOnly.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec('taskkill.exe', '/IM Mochi.exe /F', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Sleep(1000);
  end;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  AppDataDir: String;
  ResultCode: Integer;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    AppDataDir := ExpandConstant('{userappdata}\Mochi');
    if DirExists(AppDataDir) and (not UninstallSilent) then
    begin
      if MsgBox('Möchten Sie auch die persönlichen Einstellungen und Chat-Protokolle von Desktop Cat (' + AppDataDir + ') löschen?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(AppDataDir, True, True, True);
        Exec('cmdkey.exe', '/delete:Mochi/GeminiApiKey', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      end;
    end;
  end;
end;

; Inno Setup 6 Script fuer Desktop Cat (Pure Rust Edition)
#ifndef AppVersion
#define AppVersion "7.2.0"
#endif
#ifdef QaId
  #define PetMutex "DesktopCatQaPet-" + QaId
  #define SeasonsMutex "DesktopCatQaSeasons-" + QaId
  #define QaDir "{%TEMP}\desktopcat-setup-qa-" + QaId + "\app"
#else
  #define PetMutex "MochiDesktopPetMutex"
  #define SeasonsMutex "MochiSeasonsOnlyMutex"
#endif

[Setup]
#ifdef QaId
AppId=DesktopCatQa-{#QaId}
AppName=Desktop Cat QA
DefaultDirName={#QaDir}
DisableDirPage=yes
UsePreviousAppDir=no
CreateUninstallRegKey=no
OutputBaseFilename=DesktopCat-QA-{#QaId}-{#AppVersion}
#else
AppId={{B42E7A91-8D64-4CE2-A9F7-4DF869D62BC4}}
AppName=Desktop Cat
DefaultDirName={localappdata}\Programs\Mochi
OutputBaseFilename=DesktopCat-Setup-{#AppVersion}
#endif
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
AppPublisher=Nairolf
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=..\dist
SetupIconFile=..\assets\mochi.ico
UninstallDisplayIcon={app}\DesktopCat.exe
AppMutex={#PetMutex},{#SeasonsMutex}
CloseApplications=no
; Earlier updaters explicitly pass /CLOSEAPPLICATIONS. Do not register any files.
CloseApplicationsFilterExcludes=*
RestartApplications=no
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
ShowLanguageDialog=no

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

#ifndef QaId
[Tasks]
Name: "desktopicon"; Description: "Desktop-Verknüpfung erstellen"
Name: "autostart";   Description: "Desktop Cat mit Windows starten"

[InstallDelete]
; Alte PyQt6/PyInstaller Reste von <=5.x entfernen
Type: filesandordirs; Name: "{app}\_internal"
Type: files; Name: "{app}\Mochi.exe"
Type: files; Name: "{userprograms}\Mochi.lnk"
Type: files; Name: "{userdesktop}\Mochi.lnk"
#endif

[Files]
#ifdef ReleaseBinaries
Source: "..\target\release\DesktopCat.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\DesktopCat-SeasonsOnly.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\*"; DestDir: "{app}\assets"; Flags: recursesubdirs ignoreversion
#else
Source: "..\dist\DesktopCat\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
#endif
Source: "..\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

#ifndef QaId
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
#endif

[UninstallRun]
; Inno appends to existing uninstall logs. Retire the three old commands by
; reusing their RunOnceIds with a directory, which can never be an executable file.
Filename: "{app}\"; Flags: skipifdoesntexist; RunOnceId: "KillDesktopCat"
Filename: "{app}\"; Flags: skipifdoesntexist; RunOnceId: "KillDesktopCatSeasons"
Filename: "{app}\"; Flags: skipifdoesntexist; RunOnceId: "KillMochi"
#ifndef QaId
Filename: "{app}\DesktopCat.exe"; Parameters: "--restore-theme"; Flags: runhidden waituntilterminated; RunOnceId: "RestoreTheme"
#endif

[Code]
function WaitForDesktopCat(): Boolean;
var
  I: Integer;
begin
  I := 0;
  while CheckForMutexes('{#PetMutex},{#SeasonsMutex}') and (I < 20) do
  begin
    Sleep(500);
    I := I + 1;
  end;
  Result := not CheckForMutexes('{#PetMutex},{#SeasonsMutex}');
  if not Result then
  begin
    Log('Desktop Cat mutex still held after 10 seconds. Aborting.');
    SuppressibleMsgBox('Bitte Desktop Cat und die Saison-Welt beenden und erneut versuchen.', mbError, MB_OK, IDOK);
  end;
end;

function InitializeSetup(): Boolean;
begin
  Result := WaitForDesktopCat();
end;

function InitializeUninstall(): Boolean;
begin
#ifdef QaId
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{#QaDir}')) <> 0 then
  begin
    Result := False;
    Exit;
  end;
#endif
  Result := WaitForDesktopCat();
end;

#ifdef QaId
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if CompareText(ExpandConstant('{app}'), ExpandConstant('{#QaDir}')) <> 0 then
    Result := 'QA installation requires its dedicated temporary directory.';
end;
#else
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
#endif

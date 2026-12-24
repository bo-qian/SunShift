[Setup]
AppId=BoQian.SunShift.Rust
AppName=SunShift
AppVersion={#Version}
AppPublisher=Bo Qian
DefaultDirName={localappdata}\Programs\SunShift
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir={#Output}
OutputBaseFilename=SunShift-v{#Version}-x64-setup
SetupIconFile=..\assets\SunShift.ico
UninstallDisplayIcon={app}\SunShift.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
AppMutex=Local\SunShift-Rust-Settings
CloseApplications=no
RestartApplications=no
UsePreviousAppDir=yes

[Files]
Source: "{#Source}\SunShift.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\*"; DestDir: "{app}\SunShift-Documentation"; Excludes: "SunShift.exe"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{userprograms}\SunShift"; Filename: "{app}\SunShift.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\SunShift.exe"; Description: "Open SunShift"; Flags: postinstall nowait skipifsilent

[Code]
var Upgrading: Boolean;

function HasContents(const Folder: String): Boolean;
var Info: TFindRec;
begin
  Result := False;
  if not DirExists(Folder) then exit;
  if FindFirst(AddBackslash(Folder) + '*', Info) then
  try
    repeat
      if (Info.Name <> '.') and (Info.Name <> '..') then begin
        Result := True;
        break;
      end;
    until not FindNext(Info);
  finally
    FindClose(Info);
  end;
end;

function PointsToApp(const Link: String): Boolean;
var
  Shell, Shortcut: Variant;
begin
  Result := False;
  if not FileExists(Link) then exit;
  try
    Shell := CreateOleObject('WScript.Shell');
    Shortcut := Shell.CreateShortcut(Link);
    Result := CompareText(Shortcut.TargetPath, ExpandConstant('{app}\SunShift.exe')) = 0;
  except
    Result := False;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Previous, Target: String;
begin
  Result := '';
  Target := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  Upgrading := RegQueryStringValue(HKCU,
    'Software\Microsoft\Windows\CurrentVersion\Uninstall\BoQian.SunShift.Rust_is1',
    'InstallLocation', Previous);
  if Upgrading then begin
    if CompareText(RemoveBackslashUnlessRoot(Previous), Target) <> 0 then
      Result := 'Upgrade in the original folder. To change folders, uninstall the previous version first.';
    if FileExists(ExpandConstant('{userprograms}\SunShift.lnk')) and
       not PointsToApp(ExpandConstant('{userprograms}\SunShift.lnk')) then
      Result := 'The SunShift shortcut belongs to another application. Rename it before upgrading.';
  end else if FileExists(ExpandConstant('{userprograms}\SunShift.lnk')) then
    Result := 'The SunShift shortcut already exists. Rename it before installing.'
  else if HasContents(Target) then
    Result := 'Choose a separate folder. Choose an empty location to protect existing files.';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var Code: Integer;
begin
  if (CurStep = ssPostInstall) and Upgrading and
     PointsToApp(ExpandConstant('{userprograms}\SunShift (Rust).lnk')) then
    DeleteFile(ExpandConstant('{userprograms}\SunShift (Rust).lnk'));
  if (CurStep = ssPostInstall) and Upgrading and
     (FileExists(ExpandConstant('{localappdata}\SunShift-Rust\config.json')) or
      FileExists(ExpandConstant('{localappdata}\SunShift-Rust\config.backup.json'))) then
    if not Exec(ExpandConstant('{app}\SunShift.exe'), '--repair', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
      SuppressibleMsgBox('Setup finished. Check the schedule in the copy that manages your appearance.', mbInformation, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
  Exe: String;
begin
  { Run only after confirmation. Cancelling must leave the active plan untouched. }
  if CurUninstallStep <> usUninstall then exit;
  Exe := ExpandConstant('{app}\SunShift.exe');
  if not FileExists(Exe) or
     not Exec(Exe, '--uninstall', '', SW_HIDE, ewWaitUntilTerminated, Code) or
     (Code <> 0) then begin
    SuppressibleMsgBox('Uninstall stopped. Close SunShift and retry. If SunShift.exe is missing, reinstall in the same folder first.', mbError, MB_OK, IDOK);
    Abort;
  end;
end;

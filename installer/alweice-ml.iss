#ifndef Exe
  #error Run this through "cargo xtask installer"
#endif
#define Name "Alweice-ML"
#define ExeName "alweice-ml.exe"
; Windows and Inno Setup use this to tell that two installers are for the same
; program. It can never change after the first release.
#define Id "{4678854F-1DB4-4755-B252-AF0E112D1421}"
#define AppMutexName "Local\Alweice-ML"
#define SetupMutexName "Local\Alweice-ML-Setup"
; FailHash and FailLate make installers that fail on purpose, for the
; installer test. A released installer never has them.
#ifdef FailHash
  #define ExeHash "failure for the installer test"
#else
  #define ExeHash GetSHA256OfFile(Exe)
#endif

[Setup]
AppId={{#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Alweice
AppPublisherURL=https://github.com/always0537/alweice-ml
AppMutex={#AppMutexName}
SetupMutex={#SetupMutexName}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Alweice-ML
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
; The default closes the app by force, and labels that are not saved yet would
; be lost. AppMutex asks the user to close it instead.
CloseApplications=no
; The app would inherit this guard when the installer opens it, and could then
; not open some image folders that are reached through a link.
RedirectionGuard=no
ShowLanguageDialog=no
UsePreviousLanguage=no
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#ExeName}
VersionInfoVersion={#Version}
OutputDir={#OutputDir}
OutputBaseFilename=alweice-ml-{#Version}-setup
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"

[CustomMessages]
en.NewerInstalled=Alweice-ML %1 is already installed. This installer contains the older version %2, so nothing was changed.
zh.NewerInstalled=已經安裝較新的 Alweice-ML %1。這個安裝檔是較舊的 %2，沒有變更任何東西。
en.CannotBackUp=The installed version cannot be backed up, so nothing was changed. Check that the disk has free space.
zh.CannotBackUp=無法備份目前的版本，沒有變更任何東西。請確認磁碟還有空間。
en.NotReplaced=The program file was not replaced by the new version.
zh.NotReplaced=程式檔案沒有換成新的版本。
en.CannotRestore=The previous version could not be put back. It was kept here:%n%n%1%n%nRun this installer again to repair the installation.
zh.CannotRestore=無法把原本的版本放回去。它留在這裡：%n%n%1%n%n請再執行一次這個安裝檔來修復。

[Files]
; The program goes last: when another file fails, the old program was not
; touched yet.
Source: "{#License}"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "{#PackageLicenses}"; DestDir: "{app}"; DestName: "THIRD-PARTY-LICENSES.txt"; Flags: ignoreversion
Source: "{#RustLicenses}"; DestDir: "{app}"; DestName: "RUST-LICENSES.html"; Flags: ignoreversion
Source: "{#Exe}"; DestDir: "{app}"; DestName: "{#ExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#ExeName}"

[Registry]
; Writes nothing. It is here because an error in a {code:...} constant of this
; section stops the installation and undoes it. Inno Setup only shows errors from
; BeforeInstall, AfterInstall and [Icons], and then goes on.
Root: HKCU; Subkey: "{code:CheckExe}"; Flags: dontcreatekey
#ifdef FailLate
Root: HKCU; Subkey: "{code:FailForTest}"; Flags: dontcreatekey
#endif

[Run]
; [Run] comes before ssPostInstall, and ssPostInstall never comes when the
; program cannot be started. By now the installation is complete, so it is
; marked here as well, or the old program would be put back.
Filename: "{app}\{#ExeName}"; Flags: nowait; Check: Relaunch; BeforeInstall: MarkInstalled
Filename: "{app}\{#ExeName}"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\{#ExeName}.old"
Type: filesandordirs; Name: "{localappdata}\Alweice-ML\update"
Type: dirifempty; Name: "{localappdata}\Alweice-ML"

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}_is1';
var
  Installed, BackedUp, HadShortcut, OwnsSetupMutex: Boolean;

function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

// Called from [Run] for an update and from ssPostInstall for all others.
procedure MarkInstalled;
begin
  Installed := True;
end;

function InstalledExe: String;
begin
  Result := ExpandConstant('{localappdata}\Programs\Alweice-ML\{#ExeName}');
end;

// Inno Setup does not bring back a replaced file when an installation fails, so
// this copy of the old program is kept until the new one is in place.
function OldExe: String;
begin
  Result := InstalledExe + '.old';
end;

function Shortcut: String;
begin
  Result := ExpandConstant('{autoprograms}\{#Name}.lnk');
end;

// Another installer may be replacing the program at this moment. This one must
// then not repair or open anything.
function AnotherSetupRuns: Boolean;
begin
  Result := not OwnsSetupMutex and CheckForMutexes('{#SetupMutexName}');
end;

// The app starts the update and then closes, which can take a moment.
procedure WaitForApp;
var
  Waited: Integer;
begin
  Log('Waiting for Alweice-ML to close.');
  Waited := 0;
  while (Waited < 30000) and CheckForMutexes('{#AppMutexName}') do
  begin
    Sleep(200);
    Waited := Waited + 200;
  end;
end;

function InitializeSetup: Boolean;
var
  Current: String;
  CurrentVersion, NewVersion: Int64;
begin
  Result := True;
  // Before the version check: when that check ends the installer, the app has to
  // be closed already, or nothing would open it again.
  if Relaunch then
    WaitForApp;
  // The computer went off while an earlier installer was replacing the program.
  if not AnotherSetupRuns and FileExists(OldExe) and not FileExists(InstalledExe) then
    RenameFile(OldExe, InstalledExe);
  if RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', Current)
    and StrToVersion(Current, CurrentVersion) and StrToVersion('{#Version}', NewVersion)
    and (ComparePackedVersion(NewVersion, CurrentVersion) < 0) then
  begin
    SuppressibleMsgBox(FmtMessage(CustomMessage('NewerInstalled'), [Current, '{#Version}']), mbInformation, MB_OK, IDOK);
    Result := False;
  end;
end;

// Setup gets here only after it took SetupMutex. From now on, a mutex with that
// name is its own and not the one of another installer.
procedure InitializeWizard;
begin
  OwnsSetupMutex := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if FileExists(InstalledExe) then
  begin
    HadShortcut := FileExists(Shortcut);
    BackedUp := CopyFile(InstalledExe, OldExe, False);
    if not BackedUp then
      Result := CustomMessage('CannotBackUp');
  end;
end;

// When a file is in use and the user chooses to skip it, Inno Setup still calls
// the installation a success, so this looks at what is really there.
function CheckExe(Param: String): String;
var
  Same: Boolean;
begin
  Result := 'Software\Alweice-ML';
  Same := False;
  if FileExists(InstalledExe) then
    Same := CompareText(GetSHA256OfFile(InstalledExe), '{#ExeHash}') = 0;
  if not Same then
    RaiseException(CustomMessage('NotReplaced'));
end;

#ifdef FailLate
function FailForTest(Param: String): String;
begin
  Result := '';
  RaiseException('Failure for the installer test.');
end;
#endif

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    MarkInstalled;
end;

function SameFile(const A, B: String): Boolean;
begin
  try
    Result := FileExists(A) and FileExists(B) and (GetSHA256OfFile(A) = GetSHA256OfFile(B));
  except
    Result := False;
  end;
end;

procedure PutBackExe;
var
  Restored: Boolean;
begin
  Restored := SameFile(InstalledExe, OldExe);
  if not Restored then
  begin
    DeleteFile(InstalledExe);
    Restored := RenameFile(OldExe, InstalledExe) or CopyFile(OldExe, InstalledExe, False);
  end;
  if Restored then
    DeleteFile(OldExe)
  else
    SuppressibleMsgBox(FmtMessage(CustomMessage('CannotRestore'), [OldExe]), mbCriticalError, MB_OK, IDOK);
end;

// When Inno Setup undoes an installation, it also deletes a shortcut that was
// there before.
procedure PutBackShortcut;
begin
  try
    CreateShellLink(Shortcut, '', InstalledExe, '', ExtractFileDir(InstalledExe), '', 0, SW_SHOWNORMAL);
  except
    Log('The shortcut cannot be put back: ' + GetExceptionMessage);
  end;
end;

procedure DeinitializeSetup;
var
  Code: Integer;
begin
  if BackedUp and Installed then
    DeleteFile(OldExe);
  if BackedUp and not Installed then
  begin
    PutBackExe;
    if HadShortcut and FileExists(InstalledExe) and not FileExists(Shortcut) then
      PutBackShortcut;
  end;
  if Relaunch and not Installed and FileExists(InstalledExe)
    and not CheckForMutexes('{#AppMutexName}') and not AnotherSetupRuns then
    Exec(InstalledExe, '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

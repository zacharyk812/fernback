; The installer. Build it with build-installer.ps1, which passes the version.

[Setup]
AppId=io.github.zacharyk812.fernback
AppName=Fernback
AppVersion={#Version}
AppPublisher=Fernback
AppPublisherURL=https://github.com/zacharyk812/fernback
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\Fernback
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
; One question, then it installs.
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
WizardStyle=modern dynamic windows11
WizardSizePercent=100
WizardSmallImageFile=..\src\Fernback.App\Assets\Fernback.png
SetupIconFile=..\src\Fernback.App\Assets\Fernback.ico
UninstallDisplayIcon={app}\Fernback.exe
Compression=lzma2/max
SolidCompression=yes
OutputDir=out
OutputBaseFilename=Fernback-{#Version}-setup
CloseApplications=force
RestartApplications=no
; The app would inherit this from the installer, and then couldn't back up through folder links such as OneDrive's.
RedirectionGuard=no

[Files]
Source: "app\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion
Source: "..\..\..\agent\target\release\fernback.exe"; DestDir: "{app}\agent"; Flags: ignoreversion
Source: "..\..\..\vendor\restic.exe"; DestDir: "{app}\agent"; Flags: ignoreversion
Source: "licenses\restic.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\..\LICENSE"; DestDir: "{app}\licenses"; DestName: "fernback.txt"; Flags: ignoreversion

[Tasks]
Name: desktop; Description: "Add a shortcut to the desktop"; Flags: unchecked

[Icons]
Name: "{autoprograms}\Fernback"; Filename: "{app}\Fernback.exe"
Name: "{autodesktop}\Fernback"; Filename: "{app}\Fernback.exe"; Tasks: desktop

[Registry]
; Windows lists this in Settings > Apps > Startup. An update keeps what the user chose there, since that's a separate value.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Fernback"; ValueType: string; ValueData: """{app}\Fernback.exe"" --background"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"; ValueName: "Fernback"; ValueType: none; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\Fernback.exe"; Parameters: "--background"; Flags: nowait
Filename: "{app}\Fernback.exe"; Description: "Open Fernback"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\Fernback.exe"; Parameters: "--uninstall"; RunOnceId: "Quit"

[Messages]
WizardSelectTasks=Before you start
SelectTasksDesc=Fernback backs up in the background and starts when you sign in.
SelectTasksLabel2=You don't need to be an administrator. You can change when Fernback starts in its settings.
ConfirmUninstall=Do you want to uninstall %1? Your files won't be backed up after this.%n%nYour backup stays where it is. Fernback's settings and the password for your backup also stay, in AppData\Local\Fernback in your user folder, so you can install Fernback again and carry on.

[Code]
// The first page is also the last one before it installs, so its button says so.
procedure CurPageChanged(Page: Integer);
begin
  if Page = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

// Stops the running app, its agent, and any backup before their files are replaced.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  App: String;
  Code: Integer;
begin
  App := ExpandConstant('{app}\Fernback.exe');
  if FileExists(App) then
    Exec(App, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

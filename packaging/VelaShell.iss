#ifndef Version
  #error Version is required
#endif
#define Bin "..\vendor\smooth\target\fast\VelaShell.exe"
#define Tools "..\target\release"

[Setup]
AppId=montsriq.VelaShell
AppName=Vela Shell
AppVersion={#Version}
AppPublisher=montsriq
AppPublisherURL=https://github.com/montsriq/vela-shell
AppUpdatesURL=https://github.com/montsriq/vela-shell/releases
VersionInfoVersion={#Version}.0
DefaultDirName={localappdata}\Programs\Vela Shell
DefaultGroupName=Vela Shell
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.22000
WizardStyle=modern
SetupMutex=Local\VelaShellSetup
SetupIconFile=..\vendor\smooth\crates\shell\res\smooth.ico
UninstallDisplayIcon={app}\VelaShell.exe
CloseApplications=no
RestartApplications=no
Compression=lzma2
SolidCompression=yes
OutputDir=..\target\dist
OutputBaseFilename=VelaShell-Setup
ShowLanguageDialog=auto
LicenseFile=..\vendor\smooth\LICENSE

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
en.Login=Start Vela Shell when I sign in
ru.Login=Запускать Vela Shell при входе в Windows
en.Preview=Preview
ru.Preview=Предпросмотр
en.Wallpaper=Live wallpaper – Wavy Grass
ru.Wallpaper=Живые обои «Туман»
en.OpenWallpaper=Open the Wavy Grass wallpaper folder for import into Frame Rust
ru.OpenWallpaper=Открыть папку обоев «Туман» для импорта в Frame Rust
en.Quit=Exit Vela Shell
ru.Quit=Выйти из Vela Shell
en.Busy=Close Vela Shell and its tools, then try again.
ru.Busy=Закройте Vela Shell и её утилиты, затем повторите установку.
en.Conflict=Close WinRust Custom, Smooth or another shell before starting Vela Shell.
ru.Conflict=Перед запуском Vela Shell закройте WinRust Custom, Smooth или другую оболочку.

[Tasks]
Name: login; Description: "{cm:Login}"
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Bin}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Tools}\rust-explorer.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Tools}\rtaskmgr-win32.exe"; DestDir: "{app}\tools"; DestName: "Task manager.exe"; Flags: ignoreversion
Source: "{#Tools}\rs-du.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Tools}\rust-settings.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Tools}\photoview.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Tools}\wintools.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "..\custom\codex-status\codex-status.cjs"; DestDir: "{app}\codex"; Flags: ignoreversion
Source: "..\custom\codex-status\codex-status.cmd"; DestDir: "{app}\codex"; Flags: ignoreversion
Source: "..\custom\codex-status\install-hooks.cjs"; DestDir: "{app}\codex"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"
Source: "..\NOTICE.md"; DestDir: "{app}"
Source: "..\vendor\smooth\LICENSE"; DestDir: "{app}\licenses"; DestName: "GPL-3.0.txt"
Source: "..\LICENSE-MIT"; DestDir: "{app}\licenses"
Source: "..\LICENSE-APACHE"; DestDir: "{app}\licenses"
Source: "..\plugins\topbar\LICENSE-UNICODE"; DestDir: "{app}\licenses"
Source: "..\target\ThirdParty.txt"; DestDir: "{app}\licenses"
Source: "..\assets\wavy_grass_clock_v2\*"; DestDir: "{app}\Wallpapers\wavy_grass_clock_v2"; Flags: ignoreversion

[Icons]
Name: "{group}\Vela Shell"; Filename: "{app}\VelaShell.exe"; Parameters: "--shell"
Name: "{group}\{cm:Preview}"; Filename: "{app}\VelaShell.exe"; Parameters: "--preview"
Name: "{group}\{cm:Wallpaper}"; Filename: "{app}\Wallpapers\wavy_grass_clock_v2"
Name: "{group}\{cm:Quit}"; Filename: "{app}\VelaShell.exe"; Parameters: "--quit"
Name: "{userdesktop}\Vela Shell"; Filename: "{app}\VelaShell.exe"; Parameters: "--shell"; Tasks: desktopicon
Name: "{userstartup}\Vela Shell"; Filename: "{app}\VelaShell.exe"; Parameters: "--shell"; Tasks: login

[Run]
Filename: "{app}\Wallpapers\wavy_grass_clock_v2"; Description: "{cm:OpenWallpaper}"; Flags: shellexec nowait postinstall unchecked skipifsilent
Filename: "{app}\VelaShell.exe"; Parameters: "--shell"; Description: "{cm:LaunchProgram,Vela Shell}"; Flags: nowait postinstall skipifsilent; Check: CanStart
Filename: "{app}\VelaShell.exe"; Parameters: "--shell"; Flags: nowait skipifnotsilent; Check: RestartAfterUpdate

[Code]
var
  RestartShell: Boolean;

function Updating: Boolean;
begin
  Result := ExpandConstant('{param:VELAUPDATE|0}') = '1';
end;

function CanStart: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\VelaShell.exe'), '--check-shell', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if not Result and not WizardSilent then
    MsgBox(CustomMessage('Conflict'), mbInformation, MB_OK);
end;

function RestartAfterUpdate: Boolean;
begin
  Result := RestartShell and CanStart;
end;

function StopShell: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\VelaShell.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if Result then Sleep(2800);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Exe: String;
  Installed: Int64;
begin
  Exe := ExpandConstant('{app}\VelaShell.exe');
  if Updating and (not GetPackedVersion(Exe, Installed) or (ComparePackedVersion(Installed, PackVersionComponents({#StringChange(Version, ".", ",")},0)) >= 0)) then begin
    Result := 'Expected an older installation of Vela Shell.';
    exit;
  end;
  if FileExists(Exe) and (FindWindowByClassName('VelaHost') <> 0) then begin
    if not StopShell then Result := CustomMessage('Busy')
    else RestartShell := Updating;
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := True;
  if FindWindowByClassName('VelaHost') <> 0 then Result := StopShell;
  if not Result then SuppressibleMsgBox(CustomMessage('Busy'), mbError, MB_OK, IDOK);
end;

function LaunchCompanion(Path: String): Integer;
begin
  if SameText(ExtractFileExt(Path), '.msi') then begin
    if not Exec(ExpandConstant('{sys}\msiexec.exe'), '/i "' + Path + '" /norestart',
      '', SW_SHOW, ewWaitUntilTerminated, Result) then RaiseException(SysErrorMessage(Result));
  end else if not ShellExec('', Path, '', '', SW_SHOW, ewWaitUntilTerminated, Result) then
    RaiseException(SysErrorMessage(Result));
end;

#include "Companions.iss"

[Code]
procedure InitializeWizard;
begin
  if not WizardSilent and not Updating then InitCompanions;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  I: Integer;
begin
  if Step <> ssPostInstall then exit;
  for I := 0 to 2 do
    if Selected(I, WizardSilent, Updating) then FetchCompanion(I);
end;

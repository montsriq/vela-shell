[Setup]
AppName=Vela login checks
AppVersion=1
PrivilegesRequired=lowest
CreateAppDir=no
Uninstallable=no
OutputBaseFilename=TestLogin
OutputDir=..\target

[Code]
#include "Login.iss"

var
  Passed: Boolean;

function GetCustomSetupExitCode: Integer;
begin
  if Passed then Result := 0 else Result := 1;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Name, Exe, Link: String;
  Service, Folder, Task, Settings: Variant;
begin
  if Step <> ssPostInstall then exit;
  Name := 'Vela login test ' + ExtractFileName(ExpandConstant('{tmp}'));
  Exe := ExpandConstant('{tmp}\VelaShell.exe');
  Link := ExpandConstant('{tmp}\Vela Shell.lnk');
  Service := CreateOleObject('Schedule.Service');
  Service.Connect;
  Folder := Service.GetFolder('\');
  try
    ConfigureLogin(Name, Exe, Link, True, False);
    Task := Folder.GetTask(Name);
    Settings := Task.Definition.Settings;
    if (Task.Enabled = False) or (Task.Definition.Triggers.Item(1).UserId = '') or
      (Settings.ExecutionTimeLimit <> 'PT0S') or (Settings.DisallowStartIfOnBatteries = True) or
      (Settings.StopIfGoingOnBatteries = True) or (Settings.MultipleInstances <> 2) or
      (Task.Definition.Principal.RunLevel <> 0) then RaiseException('Bad logon task');
    Task.Enabled := False;
    ConfigureLogin(Name, Exe, Link, False, True);
    if Folder.GetTask(Name).Enabled then RaiseException('Disabled task re-enabled');
    ConfigureLogin(Name, Exe, Link, True, False);
    if not Folder.GetTask(Name).Enabled then RaiseException('Cannot enable task');
    ConfigureLogin(Name, Exe, Link, False, False);
    if HasLogin(Name, Exe) then RaiseException('Task remains');
    ConfigureLogin(Name, Exe, Link, False, True);
    if HasLogin(Name, Exe) then RaiseException('Opt-out ignored');
    CreateShellLink(Link, '', Exe, '--shell', '', '', 0, SW_SHOWNORMAL);
    ConfigureLogin(Name, Exe, Link, False, True);
    if FileExists(Link) or not HasLogin(Name, Exe) then RaiseException('Migration failed');
    ConfigureLogin(Name, Exe, Link, False, True);
    if not Folder.GetTask(Name).Enabled then RaiseException('Existing task lost');
    CreateShellLink(Link, '', Exe, '--preview', '', '', 0, SW_SHOWNORMAL);
    ConfigureLogin(Name, Exe, Link, False, False);
    if not FileExists(Link) or HasLogin(Name, Exe) then RaiseException('Unrelated shortcut removed');
  finally
    if HasLogin(Name, Exe) then Folder.DeleteTask(Name, 0);
  end;
  Passed := True;
  Log('Passed login tests');
end;

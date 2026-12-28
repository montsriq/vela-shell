function LoginName: String;
begin
  Result := 'Vela Shell - ' + GetUserNameString;
end;

function LoginLink: String;
begin
  Result := ExpandConstant('{userstartup}\Vela Shell.lnk');
end;

function LoginFolder: Variant;
var
  Service: Variant;
begin
  Service := CreateOleObject('Schedule.Service');
  Service.Connect;
  Result := Service.GetFolder('\');
end;

function FindLogin(Folder: Variant; Name, Exe: String): Variant;
var
  Task, Actions, Action: Variant;
begin
  Result := Null;
  try
    Task := Folder.GetTask(Name);
  except
    // При создании TASK_CREATE также исключает перезапись чужого задания.
    Task := Null;
  end;
  if VarIsNull(Task) then exit;
  Actions := Task.Definition.Actions;
  if Actions.Count = 1 then begin
    Action := Actions.Item(1);
    if SameText(Action.Path, Exe) and (Action.Arguments = '--shell') then begin
      Result := Task;
      exit;
    end;
  end;
  RaiseException('Task name already in use: ' + Name);
end;

function HasLogin(Name, Exe: String): Boolean;
begin
  Result := not VarIsNull(FindLogin(LoginFolder, Name, Exe));
end;

procedure CreateLogin(Folder: Variant; Name, Exe: String);
var
  Service, Def, Settings, Trigger, Action, Network: Variant;
  User: String;
begin
  Network := CreateOleObject('WScript.Network');
  User := Network.UserDomain + '\' + Network.UserName;
  Service := CreateOleObject('Schedule.Service');
  Service.Connect;
  Def := Service.NewTask(0);
  Def.Principal.UserId := User;
  Def.Principal.LogonType := 3;
  Settings := Def.Settings;
  Settings.ExecutionTimeLimit := 'PT0S';
  Settings.DisallowStartIfOnBatteries := False;
  Settings.StopIfGoingOnBatteries := False;
  Settings.MultipleInstances := 2; // IgnoreNew
  Settings.Priority := 4;
  Trigger := Def.Triggers.Create(9); // Вход текущего пользователя без задержки
  Trigger.UserId := User;
  Action := Def.Actions.Create(0);
  Action.Path := Exe;
  Action.Arguments := '--shell';
  Action.WorkingDirectory := ExtractFileDir(Exe);
  Folder.RegisterTask(Name, Def.XmlText, 2, Unassigned, Unassigned, 3, Unassigned); // TASK_CREATE, InteractiveToken
end;

procedure ConfigureLogin(Name, Exe, Link: String; Selected, Updating: Boolean);
var
  Folder, Task, Shell, Shortcut: Variant;
  Legacy: Boolean;
begin
  Folder := LoginFolder;
  Task := FindLogin(Folder, Name, Exe);
  Legacy := False;
  if FileExists(Link) then begin
    Shell := CreateOleObject('WScript.Shell');
    Shortcut := Shell.CreateShortcut(Link);
    Legacy := SameText(Shortcut.TargetPath, Exe) and (Shortcut.Arguments = '--shell');
  end;
  if Updating and not VarIsNull(Task) then begin
    // Сохраняем задание, включая отключение через планировщик.
    Log('Keeping existing Vela Shell task');
  end else if Selected or (Updating and Legacy) then begin
    if VarIsNull(Task) then begin
      CreateLogin(Folder, Name, Exe);
      if not HasLogin(Name, Exe) then RaiseException(Name);
    end
    else if not Task.Enabled then Task.Enabled := True;
  end else if not VarIsNull(Task) then Folder.DeleteTask(Name, 0);
  if Legacy and not DeleteFile(Link) then RaiseException(SysErrorMessage(DLLGetLastError));
end;

[Setup]
AppName=Vela companion checks
AppVersion=1
PrivilegesRequired=lowest
CreateAppDir=no
Uninstallable=no
OutputDir=..\target
OutputBaseFilename=TestCompanions

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Code]
var
  Launched: Integer;

function LaunchCompanion(Path: String): Integer;
begin
  // Только проверяем загруженный файл, сторонние программы не запускаем.
  if not FileExists(Path) then RaiseException('Missing installer');
  Launched := Launched + 1;
  Result := 0;
end;

#include "Companions.iss"

[Code]
procedure InitializeWizard;
var
  I: Integer;
begin
  InitCompanions;
  if Extras.CheckListBox.Items.Count <> 3 then RaiseException('Expected three choices');
  for I := 0 to 2 do begin
    if Extras.Values[I] then RaiseException('Opt-in required');
    Extras.Values[I] := True;
    if Selected(I, True, False) or Selected(I, False, True) then
      RaiseException('Must skip silent installs and updates');
    if Selected(I, False, False) <> Extras.CheckListBox.ItemEnabled[I] then
      RaiseException('Already installed or missing selection');
    Extras.Values[I] := False;
    if Selected(I, False, False) then RaiseException('Unchecked item');
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  I: Integer;
begin
  if (Step <> ssPostInstall) or (ExpandConstant('{param:FETCH|0}') <> '1') then exit;
  for I := 0 to 2 do FetchCompanion(I);
  if Launched <> 3 then RaiseException('Expected three verified downloads');
  // Неверная сумма должна исключить запуск даже для уже загруженного файла.
  Hashes[0] := Hashes[1];
  FetchCompanion(0);
  if Launched <> 3 then RaiseException('Bad hash accepted');
end;

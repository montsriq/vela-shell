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
  GeekDir := ExpandConstant('{tmp}\test-geek');
  GeekLink := ExpandConstant('{tmp}\test-geek.lnk');
  if Extras.CheckListBox.Items.Count <> 5 then RaiseException('Expected five choices');
  if (Names[3] <> 'Roomy') or (Names[4] <> 'Geek Uninstaller') then RaiseException('Missing apps');
  for I := 0 to GetArrayLength(Names) - 1 do begin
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
  for I := 0 to GetArrayLength(Names) - 1 do FetchCompanion(I);
  if Launched <> 4 then RaiseException('Expected four installers and no launch for Geek');
  if not FileExists(GeekLink) or not SameText(GetSHA256OfFile(GeekDir + '\geek.exe'),
    '0072b563000d8a0c58f3ed21911fecd1244f357a04c3bd7ff4a83115f98ae807') then
    RaiseException('Bad portable application or missing shortcut');
  // Неверная сумма должна исключить запуск даже для уже загруженного файла.
  Hashes[0] := Hashes[1];
  FetchCompanion(0);
  if Launched <> 4 then RaiseException('Bad hash accepted');
  GeekDir := ExpandConstant('{tmp}\invalid-geek');
  GeekLink := ExpandConstant('{tmp}\invalid-geek.lnk');
  Hashes[4] := Hashes[1];
  FetchCompanion(4);
  if FileExists(GeekLink) or DirExists(GeekDir) then RaiseException('Unverified Geek extracted');
end;

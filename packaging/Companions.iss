[CustomMessages]
en.Extras=Optional apps
ru.Extras=Дополнительные приложения
en.ExtrasHint=Choose apps to download from their publishers after setup.
ru.ExtrasHint=Что скачать с сайтов разработчиков после установки Vela Shell?
en.ExtrasNote=Only selected apps will be downloaded. Installers may request administrator permission. Geek is portable and gets a Start menu shortcut.
ru.ExtrasNote=Скачаются только выбранные программы. Установщики могут запросить права администратора. Для портативного Geek появится ярлык в меню «Пуск».
en.Arke=File manager
ru.Arke=Файловый менеджер
en.Frame=Live wallpapers
ru.Frame=Живые обои
en.Filee=File converter
ru.Filee=Конвертер файлов
en.Roomy=Disk usage and cleanup
ru.Roomy=Анализ и очистка диска
en.Geek=Remove apps · personal use only
ru.Geek=Удаление ПО · только для личных целей
en.GeekFailed=Could not save Geek Uninstaller. Check the folder and shortcut.
ru.GeekFailed=Не удалось сохранить Geek Uninstaller. Проверьте папку и ярлык.
en.Present=Already installed
ru.Present=Уже установлено
en.MB=MB
ru.MB=МБ
en.Fetch=Downloading the selected app
ru.Fetch=Загрузка выбранной программы
en.Skipped=%1 was skipped. Vela Shell is installed.%n%n%2
ru.Skipped=Пропущено приложение %1. Vela Shell уже установлена.%n%n%2
en.Failed=Installer returned code %1.
ru.Failed=Код завершения установщика %1.

[Code]
var
  Extras: TInputOptionWizardPage;
  Transfer: TDownloadWizardPage;
  Names, Files, Links, Hashes: array[0..4] of String;
  Present: array[0..4] of Boolean;
  GeekDir, GeekLink: String;

const
  Base = 'Software\Microsoft\Windows\CurrentVersion\Uninstall';

procedure DetectApps(Root: Integer);
var
  Keys: TArrayOfString;
  I: Integer;
  Name: String;
begin
  if not RegGetSubkeyNames(Root, Base, Keys) then exit;
  for I := 0 to GetArrayLength(Keys) - 1 do
    if RegQueryStringValue(Root, Base + '\' + Keys[I], 'DisplayName', Name) then begin
      if SameText(Name, 'Arke') then Present[0] := True;
      if SameText(Name, 'frame-rust') or SameText(Name, 'Frame Rust') then Present[1] := True;
      if SameText(Name, 'Filee') then Present[2] := True;
      if SameText(Name, 'Roomy') or (Pos('roomy version ', Lowercase(Name)) = 1) then Present[3] := True;
      if SameText(Name, 'Geek Uninstaller') then Present[4] := True;
    end;
end;

procedure AddApp(I: Integer; Name, Description, Size, Release, FileName, Hash: String);
var
  Status: String;
begin
  Names[I] := Name;
  Files[I] := FileName;
  Links[I] := Release + '/' + FileName;
  Hashes[I] := Hash;
  if Present[I] then Status := CustomMessage('Present')
  else Status := Size + ' ' + CustomMessage('MB');
  Extras.Add(Name + '  —  ' + CustomMessage(Description) + '  ·  ' + Status);
  Extras.CheckListBox.ItemEnabled[I] := not Present[I];
end;

procedure InitCompanions;
begin
  Extras := CreateInputOptionPage(wpSelectTasks, CustomMessage('Extras'),
    CustomMessage('ExtrasHint'), CustomMessage('ExtrasNote'), False, False);
  Transfer := CreateDownloadPage(CustomMessage('Fetch'), CustomMessage('Extras'), nil);
  Transfer.ShowBaseNameInsteadOfUrl := True;
  Present[0] := FileExists(ExpandConstant('{commonpf64}\Arke\arke.exe'));
  Present[1] := FileExists(ExpandConstant('{localappdata}\Programs\frame-rust\frame-rust.exe'));
  Present[2] := FileExists(ExpandConstant('{commonpf64}\Filee\Filee.exe'));
  Present[3] := FileExists(ExpandConstant('{localappdata}\Programs\Roomy\Roomy.exe'));
  GeekDir := ExpandConstant('{localappdata}\Programs\Geek Uninstaller');
  GeekLink := ExpandConstant('{userprograms}\Geek Uninstaller.lnk');
  Present[4] := FileExists(GeekDir + '\geek.exe') or FileExists(GeekLink);
  DetectApps(HKCU);
  DetectApps(HKLM64);
  DetectApps(HKLM32);
  AddApp(0, 'Arke', 'Arke', '22', 'https://github.com/Koimsurai/Arke/releases/download/v0.15.1',
    'arke-0.15.1-setup.exe', '55e8d52583980a3cb86066e6c6882d0847e59550278346a42fcf409b3595c9a6');
  AddApp(1, 'Frame Rust', 'Frame', '44', 'https://github.com/aliumutidiz/frame-rust/releases/download/v3.4.0',
    'frame-rust-v3.4.0-win64-setup.msi', 'ca4a1500485991c2e40fe213e29c1bcd3ef142424739bc519288c07ef0d5b240');
  AddApp(2, 'Filee', 'Filee', '143', 'https://github.com/KnifeLemon/Filee/releases/download/v2.8.0',
    'Filee-2.8.0-win-Setup.exe', 'b78aafd6fe2b232486690c9372e4f68b7efca78071e972021462e771b4b63953');
  AddApp(3, 'Roomy', 'Roomy', '69', 'https://github.com/krezio/roomy/releases/download/v0.1.9',
    'Roomy-Setup.exe', '1057e6821abea3c55f89b82af317503ce9de45851c18dfc8e054a0ff174481d2');
  AddApp(4, 'Geek Uninstaller', 'Geek', '3', 'https://geekuninstaller.com',
    'geek.7z', '48648f8df0bbea2aae27a988e8db0422f2178c2d392477ee61039c306293cdd0');
end;

function Selected(I: Integer; Silent, IsUpdate: Boolean): Boolean;
begin
  Result := False;
  if Silent or IsUpdate then exit;
  Result := not Present[I] and Extras.Values[I];
end;

procedure SaveGeek(Archive: String);
var
  Staging, Exe: String;
begin
  Staging := ExpandConstant('{tmp}\portable');
  Exe := GeekDir + '\geek.exe';
  ExtractArchive(Archive, Staging, '', False, nil);
  if FileExists(GeekLink) or not ForceDirectories(GeekDir) or
    not CopyFile(Staging + '\geek.exe', Exe, True) then RaiseException(CustomMessage('GeekFailed'));
  CreateShellLink(GeekLink, 'Geek Uninstaller', Exe, '', GeekDir, Exe, 0, SW_SHOWNORMAL);
end;

procedure FetchCompanion(I: Integer);
var
  Code: Integer;
begin
  try
    Transfer.Clear;
    Transfer.Add(Links[I], Files[I], Hashes[I]);
    Transfer.Show;
    try
      Transfer.Download;
    finally
      Transfer.Hide;
    end;
    if Files[I] = 'geek.7z' then begin
      SaveGeek(ExpandConstant('{tmp}\') + Files[I]);
      exit;
    end;
    Code := LaunchCompanion(ExpandConstant('{tmp}\') + Files[I]);
    if (Code <> 0) and (Code <> 3010) and (Code <> 1602) then
      RaiseException(FmtMessage(CustomMessage('Failed'), [IntToStr(Code)]));
  except
    Log(Names[I] + ': ' + GetExceptionMessage);
    if not Transfer.AbortedByUser then
      SuppressibleMsgBox(FmtMessage(CustomMessage('Skipped'), [Names[I], GetExceptionMessage]),
        mbError, MB_OK, IDOK);
  end;
end;

[Setup]
AppId={{09DAE0E2-415D-4190-B48A-26869DBBAF91}
AppName=Q9
AppVersion=1.1.0
AppPublisher=QBiX Team
AppPublisherURL=https://qbixteam.ru/
AppSupportURL=https://github.com/VoKiLike/q9/issues
AppUpdatesURL=https://github.com/VoKiLike/q9/releases
UsePreviousAppDir=yes
UsePreviousTasks=yes
AllowCancelDuringInstall=no
DefaultDirName={localappdata}\Programs\QBiX\Q9
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
DisableProgramGroupPage=yes
DisableWelcomePage=no
WizardStyle=modern
SetupIconFile=..\assets\Q9.ico
UninstallDisplayIcon={app}\Q9.exe
OutputDir=..\release
OutputBaseFilename=Q9-1.1.0-setup-x64
Compression=lzma2
SolidCompression=yes
CloseApplications=no
AppMutex=Local\QBiX.Q9.Desktop.InUse
VersionInfoCompany=QBiX Team
VersionInfoProductName=Q9
VersionInfoVersion=1.1.0.0
[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
[Tasks]
Name: desktopicon; Description: "Создать ярлык на рабочем столе"; Flags: unchecked
[Files]
Source: "..\release\Q9\Q9Panel.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Q9\Q9.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Q9\q9_native.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Q9\rusklm.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\release\Q9\*.md"; DestDir: "{app}"
Source: "..\release\Q9\LICENSE"; DestDir: "{app}"
Source: "..\release\Q9\data\*.bin"; DestDir: "{app}\data"
Source: "..\release\Q9\fonts\*.ttf"; DestDir: "{app}\fonts"
Source: "..\release\Q9\licenses\*.txt"; DestDir: "{app}\licenses"
[InstallDelete]
Type: files; Name: "{app}\fonts\Q9Pixel-Bold.ttf"
Type: files; Name: "{app}\fonts\Q9Pixel-Regular.ttf"
Type: files; Name: "{app}\fonts\Q9SlavonicText-Bold.ttf"
Type: files; Name: "{app}\fonts\Q9SlavonicText-Regular.ttf"
Type: files; Name: "{app}\fonts\Q9Base-Bold.ttf"
Type: files; Name: "{app}\fonts\Q9Base-Regular.ttf"
Type: files; Name: "{app}\licenses\Alegreya.txt"
Type: files; Name: "{app}\licenses\PixelifySans.txt"
[Icons]
Name: "{userprograms}\Q9"; Filename: "{app}\Q9.exe"
Name: "{userdesktop}\Q9"; Filename: "{app}\Q9.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\Q9.exe"; Description: "Открыть Q9"; Flags: nowait postinstall skipifsilent
Filename: "{app}\Q9.exe"; Parameters: "--tray"; Flags: nowait; Check: RestartAfterUpgrade
[Code]
function RestartAfterUpgrade: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:Q9UPDATE|0}') = '1');
end;

function InitializeSetup: Boolean;
var
  I: Integer;
begin
  Result := True;
  if ExpandConstant('{param:Q9UPDATE|0}') <> '0' then
  begin
    for I := 1 to 60 do
    begin
      if not CheckForMutexes('Local\QBiX.Q9.Desktop.InUse') then Exit;
      Sleep(100);
    end;
    Result := False;
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Value: String;
  Key: String;
begin
  Key := 'Software\Microsoft\Windows\CurrentVersion\Run';
  if Step = usUninstall then
    if RegQueryStringValue(HKCU, Key, 'QBiX Q9', Value) then
      if CompareText(Value, '"' + ExpandConstant('{app}\Q9.exe') + '" --tray') = 0 then
        RegDeleteValue(HKCU, Key, 'QBiX Q9');
end;

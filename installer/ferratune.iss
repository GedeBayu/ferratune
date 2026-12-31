; FerraTune installer (Inno Setup 6).
; Per-user install: no administrator rights needed for FerraTune itself.
; The optional RawAccel task downloads the official RawAccel release
; and runs its own installer (which asks for administrator rights and
; a restart, as a signed mouse driver requires).

#define MyAppName "FerraTune"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "GedeBayu"
#define MyAppExeName "FerraTune.exe"
#define RawAccelUrl "https://github.com/RawAccelOfficial/rawaccel/releases/download/v1.7.1/RawAccel_v1.7.1.zip"

[Setup]
AppId={{8F3A2C41-6D5E-4B7A-9C1D-2E4F6A8B0C3D}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/GedeBayu/ferratune
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=FerraTune-Setup-v{#MyAppVersion}
SetupIconFile=..\assets\ferratune.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Buat shortcut di Desktop"; GroupDescription: "Shortcut:"; Flags: unchecked
Name: "autostart"; Description: "Jalankan FerraTune saat Windows menyala"; GroupDescription: "Opsi:"; Flags: unchecked
Name: "rawaccel"; Description: "Unduh dan pasang driver RawAccel resmi (untuk RenAccel; butuh admin + restart)"; GroupDescription: "Komponen opsional:"; Flags: unchecked

[Files]
Source: "..\target\release\ferratune.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{autostartup}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: autostart

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Jalankan FerraTune sekarang"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  ZipPath, DestDir, PsCmd: String;
  ResultCode: Integer;
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('rawaccel') then
  begin
    ZipPath := ExpandConstant('{tmp}\RawAccel.zip');
    DestDir := ExpandConstant('{app}\RawAccel');
    try
      DownloadTemporaryFile('{#RawAccelUrl}', 'RawAccel.zip', '', nil);
    except
      MsgBox('Unduhan RawAccel gagal. FerraTune tetap terpasang; ' +
        'pasang RawAccel manual dari github.com/RawAccelOfficial/rawaccel bila perlu.',
        mbError, MB_OK);
      Exit;
    end;
    PsCmd := '-NoProfile -ExecutionPolicy Bypass -Command ' +
      '"Expand-Archive -LiteralPath ''' + ZipPath + ''' -DestinationPath ''' +
      DestDir + ''' -Force"';
    if not Exec('powershell.exe', PsCmd, '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or
       (ResultCode <> 0) then
    begin
      MsgBox('Ekstrak RawAccel gagal. FerraTune tetap terpasang.',
        mbError, MB_OK);
      Exit;
    end;
    if MsgBox('RawAccel terunduh ke folder FerraTune\RawAccel. ' +
      'Jalankan installer driver resminya sekarang? Windows akan meminta ' +
      'izin administrator dan restart sesudahnya.',
      mbConfirmation, MB_YESNO) = IDYES then
      ShellExec('runas', DestDir + '\installer.exe', '', DestDir,
        SW_SHOWNORMAL, ewNoWait, ResultCode);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    if MsgBox('Hapus juga pengaturan dan data FerraTune? ' +
      'Pilih No untuk menyimpannya (misalnya untuk pasang ulang).',
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{userappdata}\FerraTune'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\FerraTune'), True, True, True);
    end;
  end;
end;

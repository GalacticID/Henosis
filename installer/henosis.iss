; Installer Henosis (Inno Setup 6.6+). Dikompilasi oleh installer/build.ps1.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6B0E5C3A-2F4D-4B8E-9C1A-7D3E5F2A8B41}
AppName=Henosis
AppVersion={#AppVersion}
AppVerName=Henosis {#AppVersion} (pre-alpha)
AppPublisher=GalacticID
AppPublisherURL=https://github.com/GalacticID/Henosis
; Per pengguna: tidak perlu hak admin, jadi pembaruan tidak memunculkan UAC.
DefaultDirName={localappdata}\Programs\Henosis
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Henosis-Setup
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\Henosis.exe
LicenseFile=..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

; Hanya .exe. Paket unduhan tidak pernah ikut, jadi pembaruan tidak memasang
; kembali paket yang sudah dihapus pengguna.
[Files]
Source: "..\target\release\Henosis.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Henosis"; Filename: "{app}\Henosis.exe"
Name: "{autodesktop}\Henosis"; Filename: "{app}\Henosis.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Henosis.exe"; Description: "{cm:LaunchProgram,Henosis}"; Flags: nowait postinstall skipifsilent
; Pembaruan dari dalam aplikasi berjalan senyap lalu membuka aplikasi lagi.
Filename: "{app}\Henosis.exe"; Flags: nowait; Check: WizardSilent

[Code]
var
  DeleteData: Boolean;

// Kotak centang "hapus data" (tercentang sejak awal) sebelum uninstall.
// Uninstall senyap tidak menghapus data.
function InitializeUninstall(): Boolean;
var
  Form: TSetupForm;
  Box: TNewCheckBox;
  OkButton, CancelButton: TNewButton;
begin
  DeleteData := False;
  Result := True;
  if UninstallSilent then
    exit;
  Form := CreateCustomForm(ScaleX(420), ScaleY(110), False, False);
  try
    Form.Caption := 'Uninstall Henosis';

    Box := TNewCheckBox.Create(Form);
    Box.Parent := Form;
    Box.SetBounds(ScaleX(16), ScaleY(20), ScaleX(388), ScaleY(24));
    Box.Caption := 'Hapus juga data saya / Also delete my data';
    Box.Checked := True;

    OkButton := TNewButton.Create(Form);
    OkButton.Parent := Form;
    OkButton.Caption := 'OK';
    OkButton.SetBounds(ScaleX(224), ScaleY(68), ScaleX(86), ScaleY(26));
    OkButton.ModalResult := mrOk;
    OkButton.Default := True;

    CancelButton := TNewButton.Create(Form);
    CancelButton.Parent := Form;
    CancelButton.Caption := 'Batal / Cancel';
    CancelButton.SetBounds(ScaleX(318), ScaleY(68), ScaleX(86), ScaleY(26));
    CancelButton.ModalResult := mrCancel;
    CancelButton.Cancel := True;

    Result := Form.ShowModal = mrOk;
    DeleteData := Result and Box.Checked;
  finally
    Form.Free;
  end;
end;

// Daftar yang sama dengan config::wipe di src/config.rs.
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  if (Step <> usPostUninstall) or (not DeleteData) then
    exit;
  Data := ExpandConstant('{userappdata}\Henosis');
  DeleteFile(Data + '\settings.json');
  DeleteFile(Data + '\settings.json.bak');
  DeleteFile(Data + '\settings.json.tmp');
  DeleteFile(Data + '\overlay.css');
  DeleteFile(Data + '\alert.css');
  DelTree(Data + '\logos', True, True, True);
  DelTree(Data + '\lang', True, True, True);
  DelTree(Data + '\fonts', True, True, True);
  DelTree(Data + '\icons', True, True, True);
  DelTree(Data + '\packs', True, True, True);
  DelTree(Data + '\updates', True, True, True);
  RemoveDir(Data);
end;

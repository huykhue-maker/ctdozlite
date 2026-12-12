; Compiled in an isolated directory by scripts/build-nhevio-installer.ps1.
#define Publisher "Nguyễn Huy Khuê"
#define ProductVersion "0.1.7-rc.9"
#define NumericVersion "0.1.7.9"
#define Exe "{app}\App\Nhevio.exe"
#define Data "{localappdata}\Nhevio\Data"
#define Args "--gui --data-dir """"" + Data + """"""

[Setup]
AppId={{7DEFC229-A9AB-42FD-98B8-C8959CCD6863}
AppName=Nhevio
AppVersion={#ProductVersion}
AppPublisher={#Publisher}
AppPublisherURL=https://github.com/huykhue-maker/ctdozlite
AppCopyright=Nguyễn Huy Khuê · ctdoteam1110 (MIT OR Apache-2.0)
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoTextVersion={#ProductVersion}
VersionInfoProductTextVersion={#ProductVersion}
VersionInfoProductName=Nhevio
VersionInfoDescription=Cài đặt Nhevio cho Windows x64
VersionInfoCompany={#Publisher}
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Nhevio
DisableDirPage=no
DisableProgramGroupPage=yes
AllowUNCPath=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
UninstallDisplayIcon={#Exe}
UninstallDisplayName=Nhevio {#ProductVersion}
SetupIconFile=payload\App\branding\app.ico
OutputDir=output
OutputBaseFilename=Nhevio-Windows-x64-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern dynamic
CloseApplications=no
RestartApplications=no
SetupMutex=Nhevio.UserSetup.7DEFC229

[Messages]
SetupWindowTitle=Cài đặt %1
ButtonBack=< &Quay lại
ButtonNext=&Tiếp tục >
ButtonInstall=&Cài đặt
ButtonCancel=Hủy
ButtonFinish=&Hoàn tất
ButtonWizardBrowse=&Chọn...
ButtonBrowse=&Chọn...
WizardSelectDir=Thư mục cài đặt
SelectDirDesc=Bạn muốn cài [name] ở đâu?
SelectDirLabel3=Chương trình sẽ được cài riêng cho tài khoản Windows hiện tại.
SelectDirBrowseLabel=Chọn một thư mục trống. Khi cập nhật, giữ nguyên vị trí cũ.
DiskSpaceMBLabel=Cần tối thiểu [mb] MB dung lượng trống.
WizardSelectTasks=Lối tắt và khởi động
SelectTasksDesc=Chọn cách mở [name]
SelectTasksLabel2=Bạn có thể tìm [name] trong menu Start. Chọn thêm các tùy chọn bên dưới.
WizardReady=Sẵn sàng cài đặt
ReadyLabel1=Đóng [name] từ khay hệ thống trước khi tiếp tục.
ReadyLabel2a=Nhấn Cài đặt để bắt đầu hoặc Quay lại để đổi tùy chọn.
ReadyMemoDir=Thư mục cài đặt
ReadyMemoTasks=Tùy chọn
WizardPreparing=Chuẩn bị cài đặt
PreparingDesc=Đang chuẩn bị cài đặt [name].
WizardInstalling=Đang cài đặt
InstallingLabel=Vui lòng đợi trong khi cài đặt [name].
StatusCreateDirs=Đang tạo thư mục...
StatusExtractFiles=Đang giải nén...
StatusCreateIcons=Đang tạo lối tắt...
StatusSavingUninstall=Đang lưu thông tin gỡ cài đặt...
FinishedHeadingLabel=Đã cài đặt [name]
FinishedLabel=Mở [name] từ Start. Dữ liệu và nhật ký nằm trong thư mục riêng của bạn.
UninstallAppFullTitle=Gỡ cài đặt %1
ConfirmUninstall=Gỡ %1 và các lối tắt? Hồ sơ, phiên đăng nhập, lịch sử và nhật ký sẽ được giữ lại.
WizardUninstalling=Đang gỡ cài đặt
UninstallStatusLabel=Vui lòng đợi trong khi gỡ %1.
UninstalledAll=Đã gỡ %1. Dữ liệu người dùng được giữ lại.

[Tasks]
Name: "desktopicon"; Description: "Tạo lối tắt trên màn hình Desktop"
Name: "startup"; Description: "Mở Nhevio khi đăng nhập Windows"; Flags: unchecked

[Files]
Source: "payload\App\*"; DestDir: "{app}\App"; Flags: ignoreversion recursesubdirs
Source: "payload\SHA256SUMS.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "payload\HUONG_DAN.md"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; Only retire optional links selected by a previous installation.
Type: files; Name: "{userstartup}\Nhevio.lnk"; Tasks: not startup; Check: WasSelected('startup')
Type: files; Name: "{userdesktop}\Nhevio.lnk"; Tasks: not desktopicon; Check: WasSelected('desktopicon')

[Icons]
; Leave shell grouping implicit, like the verified executable. Use the same target for all links.
Name: "{userprograms}\Nhevio"; Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"; IconFilename: "{#Exe}"
Name: "{userdesktop}\Nhevio"; Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"; IconFilename: "{#Exe}"; Tasks: desktopicon
Name: "{userstartup}\Nhevio"; Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"; IconFilename: "{#Exe}"; Tasks: startup

[Run]
Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"; Description: "Mở Nhevio"; Flags: postinstall nowait skipifsilent

[Code]
function WasSelected(Task: String): Boolean;
begin
  Result := GetPreviousData(Task, '') = '1';
end;

function AppIsBusy: Boolean;
var
  Path: String;
  Stream: TFileStream;
begin
  Result := False;
  Path := ExpandConstant('{#Exe}');
  if not FileExists(Path) then exit;
  try
    Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
    Stream.Free;
  except
    Result := True;
  end;
end;

function Occupied(Path: String): Boolean;
var
  Item: TFindRec;
begin
  Result := False;
  if FindFirst(AddBackslash(Path) + '*', Item) then
  try
    repeat
      if (Item.Name <> '.') and (Item.Name <> '..') then begin
        Result := True;
        exit;
      end;
    until not FindNext(Item);
  finally
    FindClose(Item);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Root, Profile, Previous: String;
  Installed, Candidate: Int64;
begin
  Result := '';
  Root := AddBackslash(ExpandFileName(ExpandConstant('{app}')));
  Profile := AddBackslash(ExpandFileName(ExpandConstant('{#Data}')));
  Previous := GetPreviousData('Root', '');
  if (Pos(Lowercase(Profile), Lowercase(Root)) = 1) or
     (Pos(Lowercase(Root), Lowercase(Profile)) = 1) then
    Result := 'Chọn vị trí khác ngoài thư mục hồ sơ Nhevio.'
  else if (Previous = '') and Occupied(Root) then
    Result := 'Chọn thư mục trống để tránh ghi đè bản Portable hoặc dữ liệu cũ.'
  else if ((Previous = '') and FileExists(ExpandConstant('{userprograms}\Nhevio.lnk'))) or
          (WizardIsTaskSelected('desktopicon') and (not WasSelected('desktopicon')) and
           FileExists(ExpandConstant('{userdesktop}\Nhevio.lnk'))) or
          (WizardIsTaskSelected('startup') and (not WasSelected('startup')) and
           FileExists(ExpandConstant('{userstartup}\Nhevio.lnk'))) then
    Result := 'Đã có lối tắt Nhevio khác. Hãy đổi tên lối tắt đó trước khi cài đặt.'
  else if (Previous <> '') and (CompareText(Previous, Root) <> 0) then
    Result := 'Để đổi vị trí, hãy gỡ bản cài cũ trước. Dữ liệu sẽ được giữ lại.'
  else if StrToVersion(GetPreviousData('Version', '0.0.0.0'), Installed) and
          StrToVersion('{#NumericVersion}', Candidate) and (Installed > Candidate) then
    Result := 'Đã có bản mới hơn. Hãy sao lưu hồ sơ và gỡ bản mới trước khi quay lại.'
  else if AppIsBusy then
    Result := 'Hãy thoát Nhevio từ khay hệ thống trước khi cập nhật.';
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  SetPreviousData(PreviousDataKey, 'Root', AddBackslash(ExpandFileName(ExpandConstant('{app}'))));
  SetPreviousData(PreviousDataKey, 'Version', '{#NumericVersion}');
  SetPreviousData(PreviousDataKey, 'startup', IntToStr(Ord(WizardIsTaskSelected('startup'))));
  SetPreviousData(PreviousDataKey, 'desktopicon', IntToStr(Ord(WizardIsTaskSelected('desktopicon'))));
end;

function InitializeUninstall: Boolean;
begin
  Result := not AppIsBusy;
  if not Result then
    SuppressibleMsgBox('Hãy thoát Nhevio từ khay hệ thống trước khi gỡ cài đặt.', mbError, MB_OK, IDOK);
end;

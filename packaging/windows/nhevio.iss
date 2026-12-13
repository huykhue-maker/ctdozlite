; Compiled in an isolated directory by scripts/build-nhevio-installer.ps1.
#define Publisher "Nguyễn Huy Khuê"
#ifndef ProductVersion
  #error Missing verified ProductVersion
#endif
#ifndef NumericVersion
  #error Missing verified NumericVersion
#endif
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
; Inno limits FileVersion text to 20 characters. Keep the full label in ProductVersion.
VersionInfoTextVersion={#NumericVersion}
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
ConfirmUninstall=Gỡ %1 và các lối tắt? Mặc định giữ hồ sơ. Bạn sẽ được hỏi riêng trước khi xóa dữ liệu.
WizardUninstalling=Đang gỡ cài đặt
UninstallStatusLabel=Vui lòng đợi trong khi gỡ %1.
UninstalledAll=Đã gỡ ứng dụng %1.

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
Filename: "{#Exe}"; Parameters: "{#Args}"; WorkingDir: "{app}"; Description: "Mở Nhevio"; Flags: postinstall nowait skipifsilent unchecked

[Code]
function WasSelected(Task: String): Boolean;
begin
  Result := GetPreviousData(Task, '') = '1';
end;

#include "profile-cleanup.iss"

function Busy(Path: String): Boolean;
var
  Stream: TFileStream;
begin
  Result := False;
  if Missing(Path) then exit;
  try
    Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
    Stream.Free;
  except
    Result := True;
  end;
end;

function AppIsBusy: Boolean;
begin
  Result := Busy(ExpandConstant('{#Exe}')) or
    Busy(ExpandConstant('{#Data}\ctdozlite.lock'));
end;

// Read the shortcut without resolving, invoking or rewriting it. Unused slots
// preserve the IShellLinkW and IPersistFile vtable order.
type
  IShellLinkW = interface(IUnknown)
    '{000214F9-0000-0000-C000-000000000046}'
    procedure GetPath(Buffer: String; Size: Integer; FindData: Int64; Flags: DWORD); safecall;
    procedure GetIDList;
    procedure SetIDList;
    procedure GetDescription;
    procedure SetDescription;
    procedure GetWorkingDirectory(Buffer: String; Size: Integer); safecall;
    procedure SetWorkingDirectory;
    procedure GetArguments(Buffer: String; Size: Integer); safecall;
  end;
  IPersistFile = interface(IUnknown)
    '{0000010B-0000-0000-C000-000000000046}'
    procedure GetClassID;
    procedure IsDirty;
    procedure Load(Path: String; Mode: Integer); safecall;
  end;

function SameValue(Buffer, Expected: String): Boolean;
begin
  Result := (Pos(#0, Buffer) = Length(Expected) + 1) and
    (CompareText(Copy(Buffer, 1, Length(Expected)), Expected) = 0);
end;

function ShortcutMatches(Path: String; Owned: Boolean): Boolean;
var
  Obj: IUnknown;
  Link: IShellLinkW;
  Storage: IPersistFile;
  Target, Args, WorkDir: String;
begin
  Result := False;
  if not PlainPath(Path) then exit;
  Result := Missing(Path);
  if Result or (not Owned) then exit;
  try
    Obj := CreateComObject(StringToGuid('{00021401-0000-0000-C000-000000000046}'));
    Storage := IPersistFile(Obj);
    Storage.Load(Path, 0);
    Link := IShellLinkW(Obj);
    SetLength(Target, 1024);
    SetLength(WorkDir, 1024);
    SetLength(Args, 1024);
    Link.GetPath(Target, 1024, 0, 4);
    Link.GetWorkingDirectory(WorkDir, 1024);
    Link.GetArguments(Args, 1024);
    Result := SameValue(Target, ExpandConstant('{#Exe}')) and
      SameValue(WorkDir, ExpandConstant('{app}')) and
      SameValue(Args, ExpandConstant('--gui --data-dir "{#Data}"'));
  except
    Result := False;
  end;
end;

function ShortcutsSafe(Existing: Boolean): Boolean;
begin
  Result := ShortcutMatches(ExpandConstant('{userprograms}\Nhevio.lnk'), Existing) and
    ShortcutMatches(ExpandConstant('{userdesktop}\Nhevio.lnk'), Existing) and
    ShortcutMatches(ExpandConstant('{userstartup}\Nhevio.lnk'), Existing);
end;

function UnsafeTree(Path: String; Depth: Integer; MustBeEmpty: Boolean): Boolean;
var
  Item: TFindRec;
begin
  Result := True;
  if (Depth > 32) or (not PlainPath(Path)) then exit;
  if Missing(RemoveBackslashUnlessRoot(Path)) then begin
    Result := False;
    exit;
  end;
  if not FindFirst(AddBackslash(Path) + '*', Item) then exit;
  try
    repeat
      if (Item.Name <> '.') and (Item.Name <> '..') then begin
        if MustBeEmpty or ((Item.Attributes and $400) <> 0) then exit;
        if (Item.Attributes and 16) <> 0 then
          if UnsafeTree(AddBackslash(Path) + Item.Name, Depth + 1, False) then exit;
      end;
    until not FindNext(Item);
    Result := False;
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
  if (not PlainPath(Root)) or (not PlainPath(Profile + 'ctdozlite.lock')) then
    Result := 'Không thể xác minh đường dẫn cục bộ. Không dùng liên kết chuyển hướng.'
  else if (Pos(Lowercase(Profile), Lowercase(Root)) = 1) or
     (Pos(Lowercase(Root), Lowercase(Profile)) = 1) then
    Result := 'Chọn vị trí khác ngoài thư mục hồ sơ Nhevio.'
  else if (Previous <> '') and (CompareText(Previous, Root) <> 0) then
    Result := 'Để đổi vị trí, hãy gỡ bản cài cũ trước và giữ hồ sơ.'
  else if UnsafeTree(Root, 0, Previous = '') then
    Result := 'Chọn thư mục cài trống hoặc kiểm tra liên kết trong bản cài cũ.'
  else if not ShortcutsSafe(Previous <> '') then
    Result := 'Đã có lối tắt Nhevio khác. Hãy đổi tên lối tắt đó trước khi cài đặt.'
  else if (Previous <> '') and
          ((not StrToVersion(GetPreviousData('Version', ''), Installed)) or
           (not StrToVersion('{#NumericVersion}', Candidate)) or (Installed > Candidate)) then
    Result := 'Bản đã cài mới hơn hoặc không rõ phiên bản. Hãy sao lưu hồ sơ và gỡ bản mới trước khi quay lại.'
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
var
  Registered: String;
begin
  Result := RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7DEFC229-A9AB-42FD-98B8-C8959CCD6863}_is1',
    'InstallLocation', Registered) and
    (CompareText(AddBackslash(Registered), AddBackslash(ExpandConstant('{app}'))) = 0) and
    (not UnsafeTree(ExpandConstant('{app}'), 0, False)) and
    PlainPath(ExpandConstant('{#Data}\ctdozlite.lock')) and ShortcutsSafe(True);
  if not Result then begin
    SuppressibleMsgBox('Không xác minh được thư mục cài, hồ sơ hoặc lối tắt. Hãy kiểm tra trước khi gỡ.', mbError, MB_OK, IDOK);
    exit;
  end;
  Result := not AppIsBusy;
  if not Result then
    SuppressibleMsgBox('Hãy thoát Nhevio từ khay hệ thống trước khi gỡ cài đặt.', mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Profile: String;
  Removed: Boolean;
begin
  if (CurUninstallStep <> usPostUninstall) or UninstallSilent then exit;
  Profile := ExpandConstant('{#Data}');
  if Missing(Profile) then exit;
  if SuppressibleMsgBox('Bạn có muốn xóa cả dữ liệu cục bộ của mọi tài khoản Nhevio trong thư mục này?' + #13#10 +
      Profile + #13#10 + 'Chọn Không để giữ dữ liệu, kể cả khi quay lại bản cũ.',
      mbConfirmation, MB_YESNOCANCEL or MB_DEFBUTTON2, IDNO) <> IDYES then exit;
  if SuppressibleMsgBox('Xóa vĩnh viễn toàn bộ thư mục sau?' + #13#10 + Profile + #13#10 +
      'Sẽ mất tất cả phiên, khóa, lịch sử, media, cấu hình, bộ nhớ đệm, nhật ký và mọi tệp khác trong thư mục. Không thể hoàn tác. Kho ngoài thư mục không bị xóa.',
      mbError, MB_YESNOCANCEL or MB_DEFBUTTON2, IDNO) <> IDYES then exit;
  try
    Removed := RemoveProfile;
  except
    Removed := False;
  end;
  if Removed then
    MsgBox('Đã xóa thư mục ' + Profile, mbInformation, MB_OK)
  else
    MsgBox('Không thể xác nhận đã xóa hết. Dữ liệu có thể còn nguyên hoặc đã xóa một phần. Kiểm tra đường dẫn, liên kết, tệp đang mở và quyền tại ' + Profile, mbError, MB_OK);
end;

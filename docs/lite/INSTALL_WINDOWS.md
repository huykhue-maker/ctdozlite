# Nhevio RC.10 Preview cho Windows 11 x64

Nguyễn Huy Khuê phát triển bản tùy biến không chính thức dựa trên [ctdozlite của ctdoteam1110](https://github.com/ctdoteam1110/ctdozlite). Giữ ghi công upstream, giấy phép MIT hoặc Apache-2.0 và giấy phép tài nguyên trong thư mục `App`. Công cụ tạo bộ cài là [Inno Setup](https://jrsoftware.org/isinfo.php). Bản thử nghiệm này chưa ký số.

## Cài đặt và mở ứng dụng

1. Đóng Nhevio từ khay hệ thống. Kiểm tra nguồn gốc bộ cài và so sánh `Get-FileHash .\Nhevio-Windows-x64-Setup.exe` với SHA-256 của lần đóng gói tin cậy. Dừng nếu sai hoặc Windows chặn. Không tắt bảo vệ Windows.
2. Chạy bộ cài bằng quyền thường. Mặc định cài cho riêng bạn ở `%LOCALAPPDATA%\Programs\Nhevio`. Có thể chọn thư mục trống khác trên ổ cục bộ, chỉ tài khoản của bạn có quyền ghi. Tránh thư mục Portable, hồ sơ, thư mục dùng chung và liên kết chuyển hướng.
3. Desktop được chọn sẵn. Tùy chọn mở khi đăng nhập Windows mặc định tắt. Tùy chọn này tạo lối tắt trong thư mục Startup của bạn. Chạy lại Setup để đổi lựa chọn. Không có dịch vụ cập nhật.
4. Mở từ Desktop hoặc tìm **Nhevio** trong Start. Muốn ghim Taskbar, ghim từ Start để giữ tham số hồ sơ. Tránh ghim bản Portable, chạy trực tiếp EXE hoặc dùng lại biểu tượng cũ. Nút đóng cửa sổ có thể đưa ứng dụng xuống khay. Dùng **Thoát** để dừng hẳn.

Mọi lối tắt và lựa chọn mở sau cài đặt dùng gốc thư mục cài làm thư mục làm việc như launcher Portable. Đích là `App\Nhevio.exe` với `--gui --data-dir "<LocalAppData>\Nhevio\Data"`. Ứng dụng chuyển vào thư mục dữ liệu khi khởi tạo. Chạy EXE rời thiếu tham số có thể chọn hồ sơ khác. Setup giữ nguyên hành vi của EXE gốc.

- Mở `%LOCALAPPDATA%\Nhevio\Data` trong Explorer để tìm hồ sơ bản cài. Nơi này có thể chưa tồn tại trước lần mở đầu. Bản cài dùng hồ sơ riêng dù Portable có cấu hình `storage.json`. Không tự chuyển phiên. Hồ sơ trống khi mở lần đầu là bình thường.
- Nhật ký mặc định ở `%LOCALAPPDATA%\Nhevio\Data\logs\NHEVIO_RUNTIME.md`. Bật hoặc tắt tại **Cài đặt chung → Chẩn đoán**, thoát hẳn rồi mở lại. Tắt không xóa tệp cũ. Chỉ chia sẻ tệp Markdown sau khi kiểm tra. Bảo vệ toàn bộ phần còn lại của hồ sơ.
- Developer TestKit dùng ZIP riêng. FFmpeg và module Zalo độc quyền không có trong bộ cài. Xem hướng dẫn app-local trong `App\RUN_LITE_WINDOWS.md`. Tệp tự thêm do bạn quản lý.

## Sao lưu, nâng cấp và quay lại

- Thoát cả hai bản, kiểm tra Task Manager, sao lưu nguyên thư mục dữ liệu và giữ bộ cài hoặc ZIP cũ cùng checksum ngoài thư mục cài. Giữ cả tệp phụ SQLite, cấu hình, khóa và nhật ký. Khôi phục dưới cùng tài khoản Windows và máy để DPAPI còn hiệu lực. Không chia sẻ bản sao.
- Muốn chuyển từ Portable, xác định đúng nơi lưu theo `App\RUN_LITE_WINDOWS.md`. Chỉ chuyển bản sao dữ liệu khi đã thoát, trước lần mở đầu, vào hồ sơ riêng trống. Nếu dữ liệu nằm chung gốc ZIP, tách riêng các tệp ứng dụng theo manifest Portable. Không trộn hai hồ sơ. Khi chưa chắc, giữ nguyên Portable và thử bản cài bằng hồ sơ mới.
- Cập nhật cùng thư mục bằng bộ cài đã kiểm chứng. Đối chiếu `App\VERSION.txt` và `SHA256SUMS.txt` ở gốc cài. Để đổi thư mục hoặc hạ phiên bản, sao lưu trước, gỡ bản hiện tại trong **Settings → Apps → Installed apps → Nhevio**. Chọn **Không** khi được hỏi xóa dữ liệu để giữ mọi phiên.
- Quay lại bằng cách giữ riêng hồ sơ sau nâng cấp, cài lại bản cũ và bỏ chọn mở ngay. Khi Nhevio đã dừng, đổi tên thư mục Data hiện tại để lưu riêng, rồi đặt bản sao trước nâng cấp vào Data. Hoặc mở Portable đã xác minh ở thư mục riêng với `--gui --data-dir "<bản sao phục hồi>"`. Không đưa DB mới vào bản cũ. Lịch sử mới có thể chỉ còn trong bản sao sau nâng cấp.

## Gỡ cài đặt

Thoát hẳn, gỡ từ **Settings → Apps → Installed apps**. Mặc định giữ hồ sơ. Hủy gỡ, gỡ im lặng hoặc từ chối hay đóng một trong hai hộp thoại xóa đều giữ dữ liệu. RC.9 luôn giữ hồ sơ.

Khi gỡ Preview tương tác, sau khi gỡ ứng dụng, chọn **Có** tại câu hỏi xóa rồi xác nhận lần cuối **chỉ khi muốn mất toàn bộ** `%LOCALAPPDATA%\Nhevio\Data`. Kiểm tra đường dẫn hiển thị. Tất cả tài khoản, phiên, khóa, lịch sử, SQLite, tệp phụ, media, cấu hình, cache và nhật ký **cùng mọi tệp đặt trong Data** sẽ bị xóa. Đặt bản sao lưu, tệp xuất, Portable và TestKit bên ngoài trước. Không tự dọn kho tùy chỉnh bên ngoài, thư mục tải xuống hay hồ sơ Windows khác.

Nếu có liên kết chuyển hướng, tệp đang mở, thiếu quyền hoặc đường dẫn không an toàn, dừng và kiểm tra. Nếu lỗi giữa chừng có thể đã xóa một phần. Không suy ra hồ sơ đã sạch từ thông báo gỡ ứng dụng. Kiểm tra riêng thư mục Data. Không dùng lệnh xóa đệ quy thay thế.

## Dành cho người đóng gói

PowerShell 7 x64, Git, Windows và [Inno Setup 7.1.x x64](https://github.com/jrsoftware/issrc/releases/tag/is-7_1_1). Kiểm tra nguồn, chữ ký và giấy phép công cụ. Dùng checkout sạch chính xác tại commit đã dựng Portable. Lấy SHA Git 40 ký tự và hai SHA-256 từ bằng chứng build đã kiểm tra độc lập. **Không tự tính giá trị tin cậy từ ZIP đang nhận, manifest trong ZIP hoặc tệp đi kèm không xác thực.** Thiếu pin thì dừng. Kiểm tra hash bảo đảm toàn vẹn, không chứng minh nguồn gốc.

```powershell
$pins = @{ Commit = $verifiedCommit; ZipSha256 = $verifiedZip; ExeSha256 = $verifiedExe }
& ./scripts/build-nhevio-installer.ps1 @pins -PortableZip $portable -VerifyOnly
& ./scripts/build-nhevio-installer.ps1 @pins -PortableZip $portable
```

Có thể chỉ định `-IsccPath`. Script kiểm tra manifest, allowlist, PE, launcher, phiên bản và commit. Windows kiểm tra thêm metadata PE. Chỉ nhận `0.1.7-rc.10-preview.N` với N từ 1 đến 999. ProductVersion giữ nguyên nhãn, FileVersion dùng `0.1.7.(10000 + N)` để so với `0.1.7.9` của RC.9. Kết quả ở `dist/nhevio-installer/<version>-<UTC>` gồm Setup, `SHA256SUMS.txt` và `build.json`. Ghi SHA-256 Setup ra kênh tin cậy riêng. Để phục hồi dùng [đúng Setup RC.9 đã lưu](../../HANDOVER_HISTORY.md), không đóng gói lại bằng công cụ Preview.

## Nghiệm thu

1. Chạy `pwsh -NoProfile -File ./tests/installer-input.ps1` để thử ZIP, định danh Setup và bằng chứng tổng hợp. Trên Windows thử thêm `ISCC.exe tests/installer-cleanup.iss`, chạy `dist/installer-tests/fixture.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=fixture.log`. Kiểm tra exit 0 và đủ 14 dòng PASS. Fixture dùng thư mục tạm riêng.
2. Dùng máy ảo Windows 11 x64 mới, tài khoản thường, checkout cùng SHA, thư mục Setup đầy đủ và hash độc lập. Không dùng dữ liệu thật, không quét QR. Câu lệnh sau thực sự cài và gỡ. Với GUI, kiểm tra Taskbar và thoát bằng Ctrl+Q hoặc từ khay trong hai phút. Theo chỉ dẫn khi được hỏi xóa. Bỏ tham số tùy chọn tương ứng nếu chưa có bản cũ hoặc chưa thử GUI, xóa tương tác. Ghi rõ SKIP.

```powershell
& ./tests/installer-windows.ps1 @pins -Setup $setup -SetupSha256 $verifiedSetup -DisposableProfile -LaunchGui -PreviousSetup $savedRc9 -InteractiveRemoval
```

3. Đối chiếu [ma trận sản phẩm](../../PROJECT_SPEC.md#delivery). Script thử đường dẫn Unicode, hash, lối tắt, khóa, bảo toàn tệp mẫu, đổi phiên bản và phục hồi theo tham số. Thử thêm cài mặc định, bỏ chọn Desktop từ đầu, mở từng lối tắt, khay, DPI, đăng nhập Windows và ghim Start. Thử Runtime Log bật → tắt → bật qua ba lần khởi động, so hash khi tắt, thử riêng CLI và biến môi trường. Kiểm tra chức năng [RC.10](../../HANDOVER_HISTORY.md#rc10-evidence).
4. Với hồ sơ tổng hợp nhiều tài khoản, dùng bản sao trước nâng cấp, kiểm tra hash trước lần mở, migration, SQLite `PRAGMA integrity_check`, đọc và ghi tin mẫu sau khởi động lại ở cả hai hướng. Script chỉ dùng tệp đánh dấu. Không mở DB mới bằng bản cũ.
5. Dùng snapshot VM mới cho mỗi ca hủy, đóng hộp thoại, chọn mặc định, từ chối từng bước, xác nhận cả hai, khóa DB, từ chối quyền, junction và symlink trong cây và ở thư mục cha. Đặt tệp đối chứng ngoài Data. Kiểm tra tệp ngoài còn nguyên, báo lỗi khi không thể xóa, cài lại sau khi xóa phải mở hồ sơ trống.

<a name="evidence"></a>
## Kiểm tra bằng chứng

Dùng thư mục riêng ngoài Git. Tạo `evidence.json` UTF-8 theo kết quả thật. Trường `commit`, `version`, `zipSha256`, `exeSha256`, `testKitSha256`, `setupSha256` chỉ cùng ứng viên. `openBlockers` là số nguyên. `checks` là object có từng khóa theo `$NhevioChecks` trong [validator](../../packaging/windows/portable-input.ps1). Mỗi khóa có `status` và `sha256` của tệp `<khóa>.md` cùng thư mục. Trường tùy chọn `file` cho phép nhiều khóa cùng tham chiếu một biên bản, ví dụ `windows.md` trong cùng thư mục. Không cần tạo tài liệu riêng cho từng ca. Ghi môi trường, SHA, lệnh, thao tác, kết quả, giới hạn đã rà soát và loại bỏ thông tin cá nhân. Chỉ ghi PASS cho kiểm tra thực sự đạt. Dùng hash của index đã được đối chiếu độc lập.

```powershell
& ./scripts/check-nhevio-release.ps1 -Evidence $index -EvidenceSha256 $reviewedIndexHash -PortableZip $portable -TestKitZip $kit -Setup $setup
```

Thiếu PASS, còn lỗi chặn, sai artifact hoặc biên bản bị sửa đều làm lệnh thất bại. Khi bằng chứng khớp, Preview vẫn bị chặn phát hành chính thức. Công cụ chỉ đối chiếu tính nhất quán và toàn vẹn. Người duyệt phải kiểm tra nội dung, nguồn, chữ ký và kết quả thực tế. Không có thao tác công bố.

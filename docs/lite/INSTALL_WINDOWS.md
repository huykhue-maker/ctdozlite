# Nhevio 0.1.7-rc.9 cho Windows 11 x64

Nguyễn Huy Khuê phát triển bản tùy biến không chính thức dựa trên [ctdozlite của ctdoteam1110](https://github.com/ctdoteam1110/ctdozlite). Giữ ghi công upstream, giấy phép MIT hoặc Apache-2.0 và giấy phép tài nguyên trong thư mục `App`. Công cụ tạo bộ cài là [Inno Setup](https://jrsoftware.org/isinfo.php). Bản thử nghiệm này chưa ký số.

## Cài đặt và mở ứng dụng

1. Đóng Nhevio từ khay hệ thống. Kiểm tra nguồn gốc bộ cài và so sánh `Get-FileHash .\Nhevio-Windows-x64-Setup.exe` với SHA-256 của lần đóng gói tin cậy. Dừng nếu sai hoặc Windows chặn. Không tắt bảo vệ Windows.
2. Chạy bộ cài bằng quyền thường. Mặc định cài cho riêng bạn ở `%LOCALAPPDATA%\Programs\Nhevio`. Có thể chọn thư mục trống khác trên ổ cục bộ, chỉ tài khoản của bạn có quyền ghi. Tránh thư mục Portable, hồ sơ, thư mục dùng chung và liên kết chuyển hướng.
3. Desktop được chọn sẵn. Tùy chọn mở khi đăng nhập Windows mặc định tắt. Tùy chọn này tạo lối tắt trong thư mục Startup của bạn. Chạy lại Setup để đổi lựa chọn. Không có dịch vụ cập nhật.
4. Mở từ Desktop hoặc tìm **Nhevio** trong Start. Muốn ghim Taskbar, ghim từ Start để giữ tham số hồ sơ. Tránh ghim bản Portable, chạy trực tiếp EXE hoặc dùng lại biểu tượng cũ. Nút đóng cửa sổ có thể đưa ứng dụng xuống khay. Dùng **Thoát** để dừng hẳn.

Mọi lối tắt và lựa chọn mở sau cài đặt dùng gốc thư mục cài làm thư mục làm việc như launcher Portable. Đích là `App\Nhevio.exe` với `--gui --data-dir "<LocalAppData>\Nhevio\Data"`. Ứng dụng chuyển vào thư mục dữ liệu khi khởi tạo. Chạy EXE rời thiếu tham số có thể chọn hồ sơ khác. Setup giữ nguyên hành vi của EXE gốc.

- Mở `%LOCALAPPDATA%\Nhevio\Data` trong Explorer để tìm hồ sơ bản cài. Nơi này có thể chưa tồn tại trước lần mở đầu. Bản cài dùng hồ sơ riêng dù Portable có cấu hình `storage.json`. Không tự chuyển phiên. Hồ sơ trống khi mở lần đầu là bình thường.
- Nhật ký mặc định ở `%LOCALAPPDATA%\Nhevio\Data\logs\NHEVIO_RUNTIME.md`. Thoát hẳn để nhận đợt ghi cuối. Chỉ chia sẻ tệp Markdown sau khi kiểm tra. Bảo vệ toàn bộ phần còn lại của hồ sơ.
- Developer TestKit dùng ZIP riêng. FFmpeg và module Zalo độc quyền không có trong bộ cài. Xem hướng dẫn app-local trong `App\RUN_LITE_WINDOWS.md`. Tệp tự thêm do bạn quản lý.

## Sao lưu, nâng cấp và quay lại

- Thoát cả hai bản, kiểm tra Task Manager, sao lưu nguyên thư mục dữ liệu và giữ bộ cài hoặc ZIP cũ cùng checksum ngoài thư mục cài. Giữ cả tệp phụ SQLite, cấu hình, khóa và nhật ký. Khôi phục dưới cùng tài khoản Windows và máy để DPAPI còn hiệu lực. Không chia sẻ bản sao.
- Muốn chuyển từ Portable, xác định đúng nơi lưu theo `App\RUN_LITE_WINDOWS.md`. Chỉ chuyển bản sao dữ liệu khi đã thoát, trước lần mở đầu, vào hồ sơ riêng trống. Nếu dữ liệu nằm chung gốc ZIP, tách riêng các tệp ứng dụng theo manifest Portable. Không trộn hai hồ sơ. Khi chưa chắc, giữ nguyên Portable và thử bản cài bằng hồ sơ mới.
- Cập nhật cùng thư mục bằng bộ cài đã kiểm chứng. Đối chiếu `App\VERSION.txt` và `SHA256SUMS.txt` ở gốc cài. Để đổi thư mục hoặc hạ phiên bản, sao lưu trước, gỡ bản hiện tại trong **Settings → Apps → Installed apps → Nhevio**. Trình gỡ giữ hồ sơ, kể cả phiên đăng nhập.
- Quay lại bằng cách giữ riêng hồ sơ sau nâng cấp, cài lại bản cũ và bỏ chọn mở ngay. Khi Nhevio đã dừng, đổi tên thư mục Data hiện tại để lưu riêng, rồi đặt bản sao trước nâng cấp vào Data. Hoặc mở Portable đã xác minh ở thư mục riêng với `--gui --data-dir "<bản sao phục hồi>"`. Không đưa DB mới vào bản cũ. Lịch sử mới có thể chỉ còn trong bản sao sau nâng cấp.
- Không có tùy chọn tự xóa hồ sơ. Nếu chủ ý xóa dữ liệu, sau khi sao lưu, gỡ cài đặt và xác nhận đúng đường dẫn, xóa riêng **Data** trong Explorer và xác nhận khi Windows hỏi. Thao tác này có thể làm mất lịch sử và khóa cục bộ.

## Dành cho người đóng gói

Dùng PowerShell 7 x64 trên Windows, checkout nhánh `lite/implementation` và [Inno Setup 7.1.x x64](https://github.com/jrsoftware/issrc/releases/tag/is-7_1_1) từ nhà phát triển. Xác minh chữ ký và điều kiện sử dụng của công cụ. Đã thử compiler 7.1.1. Không cần Rust, MSVC, TestKit hay tải lại binary. Từ gốc checkout chạy một lệnh sau.

```powershell
pwsh -NoProfile -File .\scripts\build-nhevio-installer.ps1
```

Mặc định đọc `D:\Nhevio-Development\dist\nhevio-local\f0c211991b49-20261212T154234918Z\verified\Nhevio-Windows-x64-Portable.zip`. Có thể truyền `-PortableZip 'D:\Kho\Nhevio-Windows-x64-Portable.zip'`. Script tìm ISCC trong thư mục chuẩn, thông tin cài đặt và PATH hoặc nhận `-IsccPath 'D:\Inno Setup 7\ISCC.exe'`. Chỉ dùng công cụ tin cậy. Thêm `-VerifyOnly` để kiểm tra ZIP mà không biên dịch.

Đầu vào được ghim theo [bàn giao RC.9](https://github.com/huykhue-maker/ctdozlite/blob/e5ea122b8901d9e7b52efeb83374e62db9356e63/HANDOVER.md). Mỗi lần thành công tạo thư mục mới `dist\nhevio-installer\0.1.7-rc.9-<UTC>\` gồm Setup, `SHA256SUMS.txt` và `build.json`. So sánh checksum theo từng lượt vì timestamp và phiên bản compiler có thể làm thay đổi byte của Setup. Manifest cài đặt chứa App nguyên gốc và hướng dẫn này. Không ghi vào ZIP nguồn. Hash xác nhận tính toàn vẹn, giá trị tin cậy phải đến từ nguồn độc lập.

## Nghiệm thu

Chạy kiểm thử đầu vào từ gốc checkout bằng `pwsh -NoProfile -File .\tests\installer-input.ps1`. Bộ này tạo ZIP tổng hợp, thử các trường hợp sai SHA-256, manifest, phiên bản, launcher, PE, tệp ngoài danh sách và rà soát tĩnh cấu hình. Không chạy EXE từ ZIP.

Sau khi build, chép cả thư mục chứa Setup, `build.json`, `SHA256SUMS.txt` và checkout tương ứng sang máy ảo Windows 11 x64 hoặc tài khoản Windows thử nghiệm sạch. Dùng PowerShell 7. Đối chiếu hash với kết quả build đáng tin cậy trước khi chạy. Chọn máy ảo nếu có thể, Windows 11 Home không bắt buộc phải có Sandbox.

```powershell
pwsh -NoProfile -File .\tests\installer-windows.ps1 -Setup 'D:\Thu nghiem\Nhevio-Windows-x64-Setup.exe' -DisposableProfile -LaunchGui
```

- Script thực sự cài, cài lại, bật rồi tắt Startup và gỡ bản cài thử. Nó dừng nếu đã thấy hồ sơ hoặc lối tắt liên quan. Dùng tài khoản riêng vì script kiểm tra các thư mục Desktop, Start và Startup thật của người chạy. Hồ sơ tổng hợp được giữ lại. Nếu gián đoạn, gỡ bản cài thử từ Settings trước khi bỏ máy ảo.
- Với `-LaunchGui`, ngắt mạng máy thử nếu cần tránh truy cập dịch vụ của ứng dụng. Không quét QR. Mỗi lần cửa sổ mở, kiểm tra icon Taskbar, không có cửa sổ CMD, nhấn Ctrl+Q hoặc chọn **Thoát** trong vòng hai phút. Script kiểm tra cửa sổ, mã thoát và commit trong Runtime Log. Bỏ `-LaunchGui` để tự chạy các bước còn lại. Kiểm tra thêm bằng tay tìm kiếm trong Start, ghim, mở lại, nhóm Taskbar, DPI, thông báo và khay trên Windows thật.
- Xác minh thủ công nâng cấp chéo phiên bản khi có hai bộ cài đã kiểm chứng. Trên máy thử, tạo dữ liệu giả với bản cũ, thoát, sao lưu, cài bản mới cùng vị trí. Kiểm tra hash dữ liệu trước khi mở lại. Thử quay lại theo hướng dẫn trên và kiểm tra bản sao cũ. Thử nghiệm cài lại cùng phiên bản không xác nhận khả năng đọc DB của một phiên bản khác.

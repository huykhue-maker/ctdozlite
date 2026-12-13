# Nhevio Release Candidate trên Windows 11 x64

Bản thử nghiệm dựa trên ctdozlite v0.1.7-beta, ứng dụng độc lập của cộng đồng. Giữ README, các tệp LICENSE và notices đi kèm khi dùng bản portable. Bản này giữ phiên, chat cá nhân/nhóm, ảnh/tệp, thoại/video 1:1 và thông báo. Dữ liệu người dùng đặt ngoài ZIP. Dùng tài khoản thử nghiệm trước khi đưa dữ liệu thật vào ứng dụng.

1. Lấy `Nhevio-Windows-x64-Portable.zip` từ thư mục `verified/` của lượt build cục bộ hoặc **Artifacts** của Windows CI. So SHA-256 của ZIP với `SHA256SUMS.txt` cạnh ZIP hoặc với giá trị trong Windows CI trước khi giải nén. Sau đó so các tệp với manifest bên trong ZIP.
2. Giải nén vào thư mục người dùng có quyền ghi. Giữ các DLL app-local cùng thư mục với `Nhevio.exe`. Windows 11 cung cấp thư viện hệ điều hành và Universal CRT. Mở `START_NHEVIO.cmd` bằng quyền người dùng thường. `App/Nhevio.exe` là tệp chạy. Artifact được dùng cho smoke test và benchmark có kiểm soát. Xem kết quả test và audit trước khi dùng tài khoản thật.
3. Muốn kiểm tra video, lấy FFmpeg từ nhà cung cấp đã ghim bên dưới. Upstream tìm `ffmpeg.exe` cạnh EXE hoặc trong thư mục con `bin`. Cài đặt cục bộ sau đây lấy FFmpeg trực tiếp từ nhà cung cấp vì quyền phân phối lại chính xác binary GPL và mã nguồn tương ứng vẫn cần xác minh.

Sync V2 tìm module Wasm từ bản Zalo PC được cài trên máy. Có thể cung cấp bản sao cục bộ đáng tin trong thư mục con `zproto` của hồ sơ dữ liệu hoặc đặt `CTDOZLITE_ZPROTO_WASM` tới đường dẫn tệp. ZIP portable chỉ chứa runtime Wasmtime, mã ứng dụng và các tệp đi kèm.

Chạy đoạn dưới trong thư mục `App` của gói portable. Đoạn này sẽ dừng nếu đã có `ffmpeg.exe`.

```powershell
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath '.\Nhevio.exe')) { throw 'Open PowerShell in the portable folder' }
if (Test-Path -LiteralPath '.\ffmpeg.exe') { throw 'ffmpeg.exe already exists' }
$stage = Join-Path ([IO.Path]::GetTempPath()) ('ctdozlite-ffmpeg-' + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $stage | Out-Null
try {
    $zip = Join-Path $stage 'ffmpeg.zip'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip' -OutFile $zip
    $expected = 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ine $expected) { throw 'FFmpeg checksum mismatch' }
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $stage 'unpacked')
    $exe = @(Get-ChildItem (Join-Path $stage 'unpacked') -Recurse -File -Filter ffmpeg.exe)
    if ($exe.Count -ne 1) { throw 'Expected exactly one ffmpeg.exe' }
    Copy-Item -LiteralPath $exe[0].FullName -Destination '.\ffmpeg.exe'
    Get-FileHash -LiteralPath '.\ffmpeg.exe' -Algorithm SHA256
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
```

`--version`, PE inspection và fixture FFmpeg xác minh executable/dependency cơ bản trên CI. Camera, microphone, tray, DPAPI trên hồ sơ thật, GPU, chất lượng kết nối và cuộc gọi hai chiều cần kiểm tra trên ASUS bằng tài khoản thử nghiệm. Thiết bị capture hoặc dữ liệu phiên cá nhân chỉ dùng tại chỗ.

## Bản cài riêng cho Windows

Xem [đóng gói từ Portable RC.9, kiểm thử và rollback](INSTALL_WINDOWS.md). Bản cài dùng hồ sơ riêng ở `%LOCALAPPDATA%\Nhevio\Data`. Các ZIP Portable và Developer TestKit giữ nguyên.

## Cập nhật và quay lại bản trước

Launcher đặt thư mục làm việc ở gốc gói portable. Thư mục dữ liệu cấu hình riêng tiếp tục được dùng. Nếu hồ sơ cần chuyển tọa độ rõ ràng, truyền thư mục bằng `--data-dir`.

1. Thoát bản cũ từ menu khay. Khi tiến trình đã dừng, sao lưu toàn bộ thư mục dữ liệu, gồm `accounts`, phiên, lịch sử SQLite và các tệp đi kèm. Bảo vệ bản sao như hồ sơ gốc. Khóa DPAPI được gắn với tài khoản Windows, nên giữ cùng tài khoản và máy khi kiểm tra mở lại phiên.
2. Giải nén ZIP mới vào thư mục riêng, giữ nguyên thư mục binary cũ. So SHA-256 và đọc `App\VERSION.txt` để xác định commit.
3. Kiểm tra bản mới trên một bản sao hồ sơ. Từ gốc gói mới chạy `App\Nhevio.exe --gui --data-dir "C:\du-lieu-thu-nghiem"` trong Command Prompt. Chạy TestKit Standard và kiểm tra mở lại phiên, lịch sử và thoát.
4. Nếu cần quay lại, thoát bản mới và chạy EXE cũ với bản sao lưu trước nâng cấp. Dùng thư mục riêng cho mỗi lần phục hồi. Giữ lại hồ sơ của lượt thử để đối chiếu dữ liệu mới khi cần.

## Nhật ký runtime và Developer TestKit

Nhật ký `logs\NHEVIO_RUNTIME.md` nằm trong thư mục hồ sơ. Để tìm đúng hồ sơ, mở Command Prompt ở gốc ZIP và chạy `App\Nhevio.exe --print-data-dir`. Khi mở bằng launcher, mặc định log nằm trong `logs` cạnh `START_NHEVIO.cmd` nếu thư mục gói ghi được. Hồ sơ đã chọn hoặc cấu hình thư mục dữ liệu có thể đổi vị trí. Đóng Nhevio để lấy cả batch cuối, rồi sao chép riêng tệp Markdown nếu muốn gửi cho AI. Tệp được tạo lại ở lần ghi sau khi xóa. Để bật hoặc tắt theo hồ sơ, chọn **Cài đặt chung → Chẩn đoán**, sau đó thoát hẳn và mở lại. Tắt giữ nguyên tệp cũ. Để tắt riêng cho lần chạy, thêm `--no-runtime-log` vào lệnh mở Nhevio hoặc đặt biến môi trường `NHEVIO_RUNTIME_LOG=off`.

Để benchmark sâu, tải `Nhevio-Windows-x64-Developer-TestKit.zip` từ cùng lượt Windows CI và giải nén riêng. Gói này chứa đúng ứng dụng cùng build để chạy đối chứng. Mở `RUN_TEST.cmd` và chọn Standard. Khi cần A/B collector, chạy hai lượt với các điều kiện như nhau. Lượt bật dùng môi trường mặc định. Lượt tắt mở TestKit từ Command Prompt đã đặt `set NHEVIO_RUNTIME_LOG=off`.

## Kiểm thử trên laptop

1. Dùng một thư mục dữ liệu dành riêng cho lượt thử và đăng nhập QR từ giao diện. So với ctdozlite Full trên cùng hồ sơ thử nghiệm hoặc fixture tương đương.
2. Kiểm tra danh bạ, tìm kiếm, gửi/nhận nhóm và cá nhân, ảnh/tệp, Unicode tiếng Việt, tray và thông báo. Ngắt mạng rồi kết nối lại. Kiểm tra thứ tự, tin trùng và tin thiếu.
3. Kiểm tra gọi thoại/video đến và đi, mute, camera, kết thúc cuộc gọi và tiến trình FFmpeg sau cuộc gọi. Khởi động lại để kiểm tra lưu phiên và Sleep/Wake. Đồng bộ lịch sử hai lần trên chat cá nhân và nhóm, ghi nguồn Sync V1/V2 nếu UI báo.
4. Mở `RUN_TEST.cmd` trong gói Developer TestKit và chạy Standard với hồ sơ riêng để lấy mốc startup, idle và khay. Sau khi xem lại, gửi `Reports\AI_HANDOFF_ALL.zip` để phân tích. Đo sau đăng nhập và sau khi gọi bằng Real Usage trong mục Nâng cao. Có thể dùng `TestKit\benchmark-windows.ps1` khi cần đối chiếu bộ đếm. [Hướng dẫn benchmark](BENCHMARK_WINDOWS.md)

Gói ZIP giữ EXE nguyên trạng sau link. Windows lấy video runtime app-local sau khi thực hiện bước FFmpeg trên. Các bản so sánh Thin LTO, Full LTO và opt-level s chỉ dùng báo cáo dung lượng. Kết quả CI là smoke kỹ thuật, chưa có số đo trên ASUS.

## Thiết lập để build từ mã nguồn

Mở PowerShell x64 với Rustup, CMake, Visual Studio Build Tools (Desktop development with C++ và Windows SDK) trong môi trường Windows. Cần Python trên `PATH` khi chạy bộ test. Từ thư mục gốc checkout `lite/implementation`, chạy [script thiết lập](setup-windows.ps1).

```powershell
.\docs\lite\setup-windows.ps1 -Build -Test
```

Script tải toolchain đã ghim và các dependency trong lockfile. Có thể bỏ hai cờ nếu chỉ thiết lập. EXE release nằm ở `target\x86_64-pc-windows-msvc\release\ctdozlite.exe`. Workflow **Nhevio Windows x64** kiểm tra PE và tạo ZIP với các DLL app-local, license và checksum. Có thể bật `measure_profiles` khi chạy workflow thủ công để đo lại ba cấu hình release.

## Build và đóng gói cục bộ

Từ gốc checkout sạch trên Windows x64, dùng PowerShell 7 x64 với Rustup, Rust `1.100.1`, MSVC x64, Windows SDK, CMake và Python. Xem [script thiết lập](setup-windows.ps1) để chuẩn bị toolchain đã được phê duyệt.

```powershell
pwsh -NoProfile -File .\scripts\build-nhevio-windows.ps1 -PreflightOnly
pwsh -NoProfile -File .\scripts\build-nhevio-windows.ps1 -Jobs 1
```

Launcher dùng lockfile và cache Cargo hiện có. Lượt mặc định kiểm tra Lite, TestKit và fixture A/B của Runtime Log. Thêm `-FullRegression` để chạy bộ test Full. Truyền `-SmokeFfmpeg <ffmpeg.exe>` nếu đã có FFmpeg đúng checksum theo hướng dẫn trên. FFmpeg chỉ dùng trong kiểm tra H.264 tổng hợp.

Mỗi lượt tạo `dist/nhevio-local/<commit>-<UTC>/`. Thư mục `verified/` chứa hai ZIP và `SHA256SUMS.txt` sau khi bước xác minh hoàn tất. `evidence/` chứa provenance, log kiểm thử và báo cáo headless tổng hợp. Giải nén Developer TestKit vào thư mục có quyền ghi và chạy Standard trên desktop Windows để kiểm tra cửa sổ, tray và tài nguyên theo [quy trình benchmark](BENCHMARK_WINDOWS.md).

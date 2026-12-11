# ctdozlite baseline cho Windows 11 x64

Đây là bản kiểm thử kỹ thuật của ctdozlite upstream v0.1.7-beta, commit `57dea0efd3f2bb57c76c3e30a7179f9b5eb13ed7`. Mã ứng dụng giữ nguyên giấy phép MIT hoặc Apache-2.0 và ghi nhận tác giả upstream trong README và hai tệp LICENSE. Giữ các tệp đi kèm khi chuyển gói. Microsoft VC Runtime app-local, nếu có trong gói, theo điều khoản redistributable của Microsoft.

1. Tải gói từ **Artifacts** của Windows baseline run. So SHA-256 của ZIP bên trong với `SHA256SUMS.txt` cùng cấp trước khi giải nén. Sau đó so các tệp với manifest bên trong ZIP.
2. Giải nén vào thư mục người dùng có quyền ghi. Giữ các DLL app-local cùng thư mục với `ctdozlite.exe`. Windows 11 cung cấp thư viện hệ điều hành và Universal CRT. Artifact được dùng cho smoke test và benchmark có kiểm soát. Xem kết quả test và audit trước khi dùng tài khoản thật.
3. Muốn kiểm tra video, lấy FFmpeg từ nhà cung cấp đã ghim bên dưới. Upstream tìm `ffmpeg.exe` cạnh EXE hoặc trong thư mục con `bin`. Cài đặt cục bộ sau đây lấy FFmpeg trực tiếp từ nhà cung cấp vì quyền phân phối lại chính xác binary GPL và mã nguồn tương ứng vẫn cần xác minh.

Chạy đoạn dưới trong thư mục đã giải nén portable. Đoạn này sẽ dừng nếu đã có `ffmpeg.exe`.

```powershell
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath '.\ctdozlite.exe')) { throw 'Open PowerShell in the portable folder' }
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

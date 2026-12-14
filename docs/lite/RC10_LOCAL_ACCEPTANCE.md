# Nhevio RC.10 Preview · Một vòng nghiệm thu Windows cho Codex Local

**Chỉ kiểm thử, không phát hành.** Dùng Windows 11 x64, PowerShell 7 x64, tài khoản Windows thử riêng không có RC.9 hay dữ liệu cá nhân. Giữ nguyên Defender, SmartScreen, Execution Policy và nguồn điện. Không mở hồ sơ thật, quét QR, nhập sao lưu thật, gửi tin, gọi hay thử xóa dữ liệu. Không chạy Setup ở bước A–C. Không đổi phiên bản hoặc gắn nhãn sẵn sàng sử dụng.

## A · Chạy tự động một lần từ gốc checkout sạch

Dùng bản sao riêng của `huykhue-maker/ctdozlite`, đúng `lite/implementation`. Làm theo [AGENTS](../../AGENTS.md) khi nhánh lệch. Không ghi URL remote có thông tin đăng nhập vào biên bản. So sánh HEAD với SHA **đã được giao kiểm thử** và đầu nhánh từ GitHub. Nếu khác, không gộp kết quả giữa hai bản. Nếu chưa có toolchain/cache được duyệt, xem [thiết lập](RUN_LITE_WINDOWS.md); không đổi lockfile. Các lệnh dưới đây dùng cache Cargo có sẵn và cho phép fixture loopback. Trong cùng một cửa sổ PowerShell mới, Codex Local đặt `$env:NHEVIO_ACCEPTANCE_SHA` thành SHA 40 ký tự được giao rồi chạy A1. Không có build khác chạy song song.

| Chặng | Lệnh / điểm vào | Điều kiện đạt |
|---|---|---|
| Nguồn và công cụ | Khối A1, `-PreflightOnly` | Đúng SHA, cây sạch, Rust 1.100.1, MSVC x64, SDK, CMake, Python. |
| Hồi quy và đóng gói | A1, `-Jobs 1 -FullRegression` | Không bước lỗi. Kiểm tra đầu vào Setup, invariants, cây Lite, build release, Lite, Full, TestKit, A/B 6 mẫu, hai ZIP và báo cáo headless. Ghi cả cảnh báo và test bỏ qua. |
| Phép đo riêng | Cuối A1, `--ignored` | Bốn phép đo thực chạy. SQLite phát lại năm lần vẫn 2.048 hàng; sự kiện nhóm ghi 1–128/128, ghi rõ số rơi. Không dùng số hàng log làm số tin. |
| Nguồn gốc và tách hồ sơ | A2 | Hai ZIP đúng lượt, EXE của hai gói cùng SHA-256 với EXE build, phiên bản và commit khớp. Đường dẫn được chọn đúng hồ sơ thử. |

### A1 · Build và kiểm tra

```powershell
$ErrorActionPreference = 'Stop'
function CheckExit([string]$step) {
    if ($LASTEXITCODE -ne 0) { throw "$step : exit $LASTEXITCODE" }
}
$sha = git rev-parse HEAD
CheckExit 'HEAD'
$dirty = git status --porcelain
CheckExit 'status'
$tip = git ls-remote origin refs/heads/lite/implementation
CheckExit 'origin'
$expected = $env:NHEVIO_ACCEPTANCE_SHA
if (!$tip -or $dirty -or $expected -cne $sha -or $sha -cnotmatch '^[0-9a-f]{40}$' -or ($tip -split '\s+')[0] -cne $sha) {
    throw 'Checkout khác mốc cần kiểm thử hoặc còn thay đổi'
}
$env:CARGO_NET_OFFLINE = 'true'
$env:RUST_TEST_THREADS = '1'
$target = 'x86_64-pc-windows-msvc'
$build = '.\scripts\build-nhevio-windows.ps1'
pwsh -NoProfile -File $build -PreflightOnly
CheckExit 'preflight'
$pattern = "dist/nhevio-local/$($sha.Substring(0,12))-*"
$old = @(Get-ChildItem -Path $pattern -Directory -ErrorAction SilentlyContinue | ForEach-Object FullName)
pwsh -NoProfile -File $build -Jobs 1 -FullRegression
CheckExit 'Windows build'
$new = @(Get-ChildItem -Path $pattern -Directory | Where-Object { $_.FullName -notin $old })
if ($new.Count -ne 1) { throw 'Không xác định được một lượt build mới' }
$run = $new[0].FullName
$steps = Import-Csv "$run/evidence/steps.tsv" -Delimiter "`t"
if (!$steps -or ($steps | Where-Object exit_code -ne '0')) { throw 'Kiểm tra steps.tsv' }
$steps | Format-Table
rustup run 1.100.1 cargo test --locked --target $target --no-default-features --features lite --lib --test rc10_correctness_log --test sqlite_replay_benchmark -- --ignored --test-threads=1 --nocapture
CheckExit 'measurements'
```

Nếu có FFmpeg đã kiểm tra độc lập, thêm `-SmokeFfmpeg $ff` vào **lệnh build duy nhất**, với `$ff` là đường dẫn tuyệt đối. Nếu không có, ghi SKIP cho H.264 chưa thử. Không đưa FFmpeg vào ZIP. Nếu lỗi, giữ kết quả một phần ở `evidence` và dừng chặng phụ thuộc. Không lấy thư mục `verified` cũ, không chuyển SKIP thành PASS. Xem `lite-tests.txt`, `full-tests.txt`, `testkit-tests.txt`, `runtime-log-ab.txt`, `AI_HANDOFF_HEADLESS.zip` trong `$run/evidence`.

Kiểm tra đã chạy các bộ `roster_visibility_regressions`, `rc10_group_members`, `rc10_correctness_log`, `rich_card_regressions`, `history_pagination_regressions`, `startup_history_regressions`, `location_map_integration` và các ca nháp trong lib. Khi cần cô lập lỗi, chạy đúng bộ, ví dụ `rustup run 1.100.1 cargo test --locked --target $target --no-default-features --features lite --test roster_visibility_regressions -- --test-threads=1`. Ghi cả lần lỗi đầu. Không tăng ngưỡng 500 ms của ca vị trí.

### A2 · Mở hai gói vừa tạo, không dùng hồ sơ đã lưu

Chỉ dùng với sản phẩm của **chính** A1. Script đóng gói tự giải nén ở đường dẫn Unicode và kiểm manifest. Đối chiếu thêm SHA bên dưới là kiểm tra nhất quán nội bộ, **không** phải nguồn pin độc lập để đóng gói Setup hoặc chạy tệp tải về.

```powershell
$portable = "$run/verified/Nhevio-Windows-x64-Portable.zip"
$kit = "$run/verified/Nhevio-Windows-x64-Developer-TestKit.zip"
$base = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ("Nhevio thử " + [guid]::NewGuid()))).FullName
Expand-Archive -LiteralPath $portable -DestinationPath "$base/Portable"
Expand-Archive -LiteralPath $kit -DestinationPath "$base/Kit"
$meta = rustup run 1.100.1 cargo metadata --locked --no-deps --format-version 1
CheckExit 'metadata'
$release = Join-Path ($meta | ConvertFrom-Json).target_directory "$target/release/ctdozlite.exe"
$app = "$base/Portable/App/Nhevio.exe"
$kitApp = "$base/Kit/App/Nhevio.exe"
Get-FileHash -Algorithm SHA256 -LiteralPath $portable,$kit,$release,$app,$kitApp | Select-Object Hash,Path
$hashes = @(Get-FileHash -LiteralPath $release,$app,$kitApp | Select-Object -ExpandProperty Hash -Unique)
if ($hashes.Count -ne 1) { throw 'Binary không đồng nhất' }
foreach ($bundle in @('Portable','Kit')) {
    $v = Get-Content -LiteralPath "$base/$bundle/App/VERSION.txt"
    if ($v -cnotcontains "Commit=$sha" -or $v -cnotcontains 'Product=Nhevio' -or
        !($v -cmatch '^Version=0\.1\.7-rc\.10-preview\.[1-9][0-9]{0,2}$')) { throw 'Sai build' }
}
$profile = (New-Item -ItemType Directory -Path "$base/.temporary-profile").FullName
$result = "$base/selected.txt"
$p = Start-Process -FilePath $app -WorkingDirectory "$base/Portable" -ArgumentList @('--data-dir', ('"{0}"' -f $profile), '--print-data-dir') -RedirectStandardOutput $result -PassThru
if (!$p.WaitForExit(15000)) { throw 'Hết thời gian kiểm tra hồ sơ' }
$p.WaitForExit()
if ($p.ExitCode -ne 0 -or (Get-Content -LiteralPath $result -Raw).Trim() -ine $profile) { throw 'Sai hồ sơ' }
```

## B · Desktop Windows, dữ liệu giả

1. **TestKit thật:** `Start-Process -FilePath "$base/Kit/TestKit/TestKit.exe" -WorkingDirectory "$base/Kit" -Wait`. Giữ **Standard**, chọn **Bắt đầu** một lần, đợi xong rồi đóng. Kiểm tra `Kit/Reports/AI_HANDOFF_ALL.zip` → `BENCHMARK.json`, trạng thái từng bước, cửa sổ, khay, khôi phục, thoát, crash/timeout và worker. Một lượt mới có thể thay ZIP này. Không chạy lại ba chế độ nếu không cần. Không cần người dùng tự tổng hợp nhiều báo cáo.
2. **Giao diện giả lập:** `TestKitFixture.exe` trong ZIP mặc định **không** bật `testkit-ui-preview`. Dùng lệnh dưới để Cargo chạy binary debug riêng, không đụng bản release. Mỗi cảnh tự tạo một thư mục con tuyệt đối **chưa tồn tại**, không đăng nhập. Quan sát rồi thoát hẳn bằng Ctrl+Q trước cảnh sau. Nếu thiếu desktop, ghi BLOCKED, không coi headless là PASS giao diện.

```powershell
foreach ($scene in @('search','attachment','cards','settings')) {
    foreach ($theme in @('light','dark')) {
        $dir = Join-Path $base ("ui-" + [guid]::NewGuid())
        rustup run 1.100.1 cargo run --locked --target $target --no-default-features --features lite,testkit-ui-preview --bin TestKitFixture -- --preview-ui $dir $scene $theme 1080 700
        CheckExit "$scene/$theme"
    }
}
```

- **P0:** `search` phải tô tin thứ hai trong hai tin trùng chữ, giữ nháp B, không mang tệp A sang B. Fixture kiểm cả đổi hội thoại qua hàm popup, không chứng minh popup Windows thật. `attachment` hiển thị tệp và nháp mẫu; thử chuyển A → B → A, hủy, không gửi. Chỉ dùng tệp tổng hợp. Kiểm tra nhập tiếng Việt, focus, Ctrl+F, Esc, Enter và Shift+Enter ở ô thử.
- **P1:** `cards` có tên và mô tả, tên dài xuống dòng, thẻ thiếu tên không có nút sao chép. Kiểm tra sao chép tên trên clipboard thử trống. `settings`: chữ, viền, nút không bị cắt. Quan sát thêm ở cửa sổ hẹp và 100/125/150% trên desktop thử đã cấu hình; ghi mức thực, không đổi thiết lập máy cá nhân. Cảnh bổ sung hợp lệ: `chat`, `toast`, `image`, `call`. Đây chỉ là giao diện, không phải cuộc gọi thật.
- **Chẩn đoán:** nếu thử Portable, chỉ sau A2, mở `Start-Process -FilePath $app -WorkingDirectory "$base/Portable" -ArgumentList @('--gui','--data-dir',('"{0}"' -f $profile)) -Wait`. Không quét QR. Thoát hẳn từ khay. Đối chiếu SHA build và hash `$profile/logs/NHEVIO_RUNTIME.md` trước/sau từng lượt. Mặc định tạo hoặc ghi nối; thêm `--no-runtime-log` riêng, rồi thử riêng biến môi trường tiến trình `NHEVIO_RUNTIME_LOG=off` trong shell con: không được tạo hay ghi thêm khi tắt. Khởi động lại mặc định phải ghi tiếp. Công tắc trong app nếu cần đăng nhập chuyển sang C.
- **Mốc hiệu năng nghiên cứu:** ghi riêng thời gian sẵn sàng (<1 giây), CPU idle trung bình toàn máy (<0,1%), Private Working Set chưa đăng nhập 30–60 MiB, sau đăng nhập 50–100 MiB chỉ nếu được phép. Không lấy kích thước ZIP hoặc Private Bytes thế cho Private Working Set. So cùng ASUS, nguồn, DPI, focus, chế độ và pha; ghi cả độ phủ, trung vị, P95 và lần không đạt. Đây không phải chứng nhận tiết kiệm pin.

**Phân biệt chế độ.** GUI TestKit: Express, Standard, Deep; `--advanced` mở bảng nâng cao. CLI trực tiếp trên `TestKit.exe`: `--ci-preflight`, `--ci-automatic`, `--ci-automatic-cancelled`, `--ci-automatic-cancel-after-package`, `--ci-media`, `--ci-full-data`. A1 chạy bốn chế độ đầu qua đóng gói. Hai ca hủy thành công trả 0 nhưng báo cáo phải là `cancelled`. `--ci-automatic` chạy Deep headless, không đo desktop hay gọi thật. Không có cờ `--standard`. `RUN_TEST.cmd` chỉ chuyển tiếp `--ci-preflight`; cờ khác mở GUI. Không dùng `--offline` cho Nhevio Lite.

## C · Cổng riêng cho người thử và thiết bị được phép

**Mặc định SKIP.** Chỉ người được phép sử dụng tài khoản thử, điện thoại và đích thử riêng mới xác nhận các ca sau. Codex không tự đăng nhập, nhắn, đổi quyền nhóm, gọi, đọc hồ sơ thật hay tiếp cận phần bị giới hạn. Gom thành **một** phiên kiểm tra. Không có quyền cho một thao tác thì để mở ca đó.

1. **P0, cộng đồng:** so cùng vai trò và thời điểm với ứng dụng chính thức, thêm nhóm thường làm đối chứng. So tổng, số ID được phép, hồ sơ có tên, danh sách, gợi ý @, avatar ghép trước/sau làm mới hợp lệ, thu hẹp, tải lỗi, mở lại và đổi tài khoản. Không tự bổ sung ID từ nguồn khác. `GROUP_ROSTER`: tách `input.list_entries/map_entries/sample_entries`, `returned`, `loaded`, `reported`, `displayed`, `coverage`, `fetch`. Danh sách rỗng tường minh khác thiếu trường. Tổng 0 và danh sách rỗng nhưng map còn mục phải là partial, không được hiện người cũ. Tổng 0 và nguồn thống nhất mới là complete. Không có mã riêng phân biệt mọi bất đồng; partial không chứng minh lỗi, quyền hay thiếu người.
2. **P0, dữ liệu:** theo [biên bản](RC10_WINDOWS_VALIDATION.md), phân biệt V2/V1, chờ, tải, hủy, gói muộn, thử lại, ghi, mở lại khi thiết bị thử ngoại tuyến. Đếm tin mẫu bằng ID trong fixture, không suy từ số hội thoại. Hai tin giống chữ khác ID phải còn hai; nhập lại không nhân bản. Tin đi đã thu hồi, tin xóa/hết hạn không được hiện lại nội dung, ảnh hay hành động khi mở lại. Không suy nguyên nhân Android `-1`.
3. **P0, đích:** nếu có sẵn dữ liệu thử, kiểm tra chuyển qua tìm kiếm, Đã lưu, popup thật, PIN, chuyển phiên, nháp mới trước ACK, tệp chuẩn bị muộn và gửi lỗi. Không lẫn A/B, không ghi đè nháp, không tạo trạng thái thành công giả. Kiểm tra mở tin ngoài trang, khoảng trống, tải tiếp và album. Tệp chờ chỉ trong RAM, tối đa 50 toàn phiên. Không dùng ca thật để thay fixture gây lỗi.
4. **P1:** nhóm lớn cuộn lên xuống, ảnh thu nhỏ, thẻ liên hệ, bản đồ, liên kết, mở/lưu tệp và media. So `image_stages` theo từng lượt để tách cache, HTTP, giải mã, loại hàng chờ. Gọi 1:1, mic/camera và xác nhận phía nhận là các bước cần quyền riêng. Xem [ma trận](FEATURE_COMPLETENESS.md) cho ca chưa phủ.

## D · Setup và kết luận

**VM dùng một lần, không liên quan A–C.** Chỉ khi có pin độc lập và bản RC.9 phục hồi riêng, theo [nghiệm thu cài đặt](INSTALL_WINDOWS.md#nghiệm-thu). Chạy VerifyOnly trước, rồi mới xét build riêng. Kiểm tra lối tắt, GUI, nâng cấp, rollback từ bản sao trước nâng cấp, bảo toàn dữ liệu, NTFS và các lựa chọn gỡ. Không thử Setup trên tài khoản đang dùng. Thiếu VM, pin hoặc quyền: BLOCKED, không thay bằng Wine.

Giao **một biên bản đã lọc** ngoài Git: `SHA nguồn | phiên bản | SHA-256 EXE/ZIP | Windows/MSVC/DPI | chặng | lệnh | exit | đạt/lỗi/bỏ qua | quan sát | bước tiếp`. Không đính kèm ZIP/log thô, QR, ID, tên, số điện thoại, URL, nội dung, đường dẫn cá nhân, DB, khóa hoặc ảnh thật. Bất kỳ P0 lỗi nào chặn nghiệm thu. Chưa thử Windows hay thiết bị phải ghi rõ, không kế thừa kết quả bản cũ. [Cổng phát hành](INSTALL_WINDOWS.md#evidence) vẫn chặn Preview dù tất cả test tổng hợp đạt.

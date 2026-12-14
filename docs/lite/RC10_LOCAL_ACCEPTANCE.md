# Nhevio RC.10 Preview · Một vòng nghiệm thu Windows cho Codex Local

**Chỉ kiểm thử, không phát hành.** Dùng Windows 11 x64, PowerShell 7 x64, tài khoản Windows thử riêng không có RC.9 hay dữ liệu cá nhân. Giữ nguyên Defender, SmartScreen, Execution Policy và nguồn điện. Không mở hồ sơ thật, quét QR, nhập sao lưu thật, gửi tin, gọi hay thử xóa dữ liệu. Không chạy Setup ở bước A–C. Không đổi phiên bản hoặc gắn nhãn sẵn sàng sử dụng.

## Thử nhanh tối nay · không cần build lại

1. Chọn Portable ZIP từ đúng lượt GitHub đã xác minh, so SHA-256 rồi giải nén vào **thư mục mới**. Nếu bản mới không đạt hoặc chưa có, dùng [Preview dự phòng a6b32b8](https://github.com/huykhue-maker/ctdozlite/actions/runs/49228887701), không trộn DLL/EXE giữa các gói.
2. Từ PowerShell trong thư mục đã giải nén, mở với hồ sơ hoàn toàn riêng. Không dùng launcher mặc định, không cài đè và không tắt bảo vệ của Windows:

   ```powershell
   $profile = Join-Path $env:LOCALAPPDATA ("Nhevio-Preview-UX-" + [guid]::NewGuid())
   .\App\Nhevio.exe --gui --data-dir "$profile"
   ```

3. Không đăng nhập ở lượt đầu: thử **Tab/Shift+Tab**, mở/đóng khung thiết lập nếu truy cập được, co hẹp cửa sổ và thoát hẳn. Nếu có tài khoản thử được phép, thử có chọn lọc: đổi hai cuộc hội thoại khi còn nháp, tìm và nhảy tới đúng tin, mở một ảnh/tệp rồi đóng lại. Đối chiếu Light/Dark và trạng thái tắt chuyển động nếu sẵn có. Không đụng hồ sơ RC.9.
4. Có vấn đề chỉ cần gửi **một** ghi chú: SHA, thao tác, kết quả mong đợi/thực tế, chủ đề giao diện và nếu cần các mục số liệu liên quan trong Runtime Log. Không gửi nội dung tin, tên, mã QR, đường dẫn hồ sơ, ảnh thật hoặc tệp log thô.

## A · Một lệnh cho Codex Local

Dùng **bản sao mới** ở đường dẫn ngắn, đúng nhánh, không đặt trong hồ sơ, thư mục đồng bộ hoặc thư mục cài. Không dùng checkout có tệp cá nhân, kể cả tệp bị Git bỏ qua. Từ thư mục cha được phép ghi, ví dụ:

```powershell
git clone -c core.autocrlf=false --single-branch --branch lite/implementation https://github.com/huykhue-maker/ctdozlite.git nv-preview
if ($LASTEXITCODE) { throw 'Cần thư mục mới; không ghi đè checkout cũ' }
Set-Location -LiteralPath nv-preview
```

Đối chiếu `git rev-parse HEAD` với **SHA 40 ký tự đã giao** trước khi chạy mã. Nếu lệch, dừng và báo, không tự thay SHA bằng HEAD mới. Từ gốc bản sao sạch, thay `<SHA>` bằng giá trị này. Khi có desktop Windows thử riêng đang hoạt động:

```powershell
pwsh -NoProfile -NonInteractive -File .\scripts\build-nhevio-windows.ps1 -PreviewSha <SHA> -PreviewDesktop
```

- Không có desktop tương tác: **bỏ** `-PreviewDesktop`, ghi `desktop=not_run`. Khi bật, cửa sổ tổng hợp TestKit tự chạy khoảng 12 giây sau khởi tạo, tự thoát, không dùng tài khoản. Đây không phải xác nhận GUI sản phẩm.
- Tùy chọn: thêm `-PreviewFfmpegZip <đường-dẫn-ZIP>` cho bản [FFmpeg 9.1 đã ghim](RUN_LITE_WINDOWS.md). Chỉ đọc ZIP cục bộ, kiểm SHA-256 trước giải nén, không đóng gói FFmpeg. Không có ZIP thì H.264 = SKIP; không coi là đã thử video. Bản chưa xác thực hay bài thử lỗi đều chặn nghiệm thu. Không truyền EXE ngoài vào lượt Preview.
- Cần sẵn PowerShell 7 x64, Rustup với Rust 1.100.1 MSVC x64, Visual Studio C++ x64, Windows SDK, Git, Python và CMake theo [thiết lập](RUN_LITE_WINDOWS.md). Không tự cài công cụ, đổi chính sách, mua hạ tầng hay đổi lockfile. Script nạp dependency còn thiếu bằng `cargo fetch --locked` cho app **và** TestKit trên đích MSVC, sau đó build và test Cargo ngoại tuyến. Nếu máy đã khóa Cargo ngoại tuyến, cần sẵn cache cả hai; không gỡ chính sách khi thiếu cache. GitHub vẫn phải truy cập được để xác minh nhánh. Tạo mới thư mục target, một job; cần đủ dung lượng, chưa biết thời gian build lần đầu.

### Kết quả / điều kiện dừng

Chỉ lấy lượt vừa chạy có mã thoát 0. Mỗi lượt có thư mục riêng `dist/nhevio-local/<12 ký tự SHA>-<UTC>/`. Script so lại HEAD, origin HTTPS, nhánh, trạng thái sạch và GitHub ở đầu và cuối; tách APPDATA, LOCALAPPDATA của tiến trình thử. Không có thay đổi cấu hình lưu trữ của người dùng.

| Nơi kiểm tra trong lượt | Điều kiện |
| --- | --- |
| `evidence/preview.json`, `provenance.txt`, `steps.tsv` | SHA, phiên bản, Rust/MSVC/SDK, hash hai lockfile, số test đạt/bỏ qua và số dòng cảnh báo. Các lệnh có mã thoát 0. Không dùng riêng TSV hay JSON thay cho mã thoát cuối. |
| `evidence/lite-tests.txt`, `full-tests.txt`, `testkit-tests.txt` | Invariants, validator đầu vào Setup tổng hợp, dependency Lite, hai cấu hình, TestKit. Không nhận bộ rỗng, có lỗi hay lọc bớt. Đọc cảnh báo. |
| `evidence/runtime-log-ab.txt`, `measurements.txt`, `testkit-export.txt` | A/B 3 bật + 3 tắt, WAL đơn/lô, SQLite phát lại 5 lần còn 2.048 hàng, có sự kiện nhóm trên 128 lần thử, 51 lượt xuất báo cáo TestKit × 900 mẫu giả. Số bản ghi thiếu không phải bằng chứng mất tin. |
| `evidence/AI_HANDOFF_HEADLESS.zip` và `render.json` nếu bật desktop | Kiểm gói, TestKit headless, hai điểm hủy; riêng desktop cần khung hình, texture, SQLite, worker kết thúc và nhả handle. Không xác minh trình điều khiển đã trả VRAM. |
| `verified/` | Hai ZIP Portable và Developer TestKit, `SHA256SUMS.txt`. Đối chiếu manifest, PE x64, phiên bản, SHA nguồn, EXE app của hai ZIP và hai EXE công cụ với chính đầu ra build. Đây là kiểm nhất quán nội bộ, **không phải** pin độc lập cho Setup. |
| `try/TRY_NHEVIO.cmd` | Sau khi kiểm `--print-data-dir`, có thể **tự mở** bản thử bằng tệp này. Nó đặt rõ `--data-dir` riêng; không dùng launcher mặc định có thể chọn cấu hình đã lưu. Không di chuyển riêng tệp lệnh. |

Nếu lỗi, giữ nguyên bằng chứng từng phần. Không chạy lại tới khi xanh, không dùng thư mục cũ. Ghi lần lỗi đầu, chặng bị chặn và ca tái hiện. Kiểm các bộ `roster_visibility_regressions`, `rc10_group_members`, `rc10_cache_failure`, `rc10_correctness_log`, `rich_card_regressions`, `history_pagination_regressions`, `startup_history_regressions`, `location_map_integration` và ca nháp khi cần khoanh vùng. Không nới ngưỡng 500 ms của ca vị trí.

Trong B, đặt `$base` thành đường dẫn tuyệt đối đến `try` của đúng lượt, `$profile = Join-Path $base '.temporary-profile'`, `$app = Join-Path $base 'Portable/App/Nhevio.exe'`, `$target = 'x86_64-pc-windows-msvc'`. Nếu chưa có `try/Kit` do không bật desktop, chỉ giải nén Developer TestKit cùng lượt sau khi so SHA-256 vào thư mục mới đó.

## B · Desktop Windows, dữ liệu giả

1. **TestKit thật:** `Start-Process -FilePath "$base/Kit/TestKit/TestKit.exe" -WorkingDirectory "$base/Kit" -Wait`. Giữ **Standard**, chọn **Bắt đầu** một lần, đợi xong rồi đóng. Kiểm tra `Kit/Reports/AI_HANDOFF_ALL.zip` → `BENCHMARK.json`, trạng thái từng bước, cửa sổ, khay, khôi phục, thoát, crash/timeout và worker. Một lượt mới có thể thay ZIP này. Không chạy lại ba chế độ nếu không cần. Không cần người dùng tự tổng hợp nhiều báo cáo.
2. **Giao diện giả lập:** `TestKitFixture.exe` trong ZIP mặc định **không** bật `testkit-ui-preview`. Dùng lệnh dưới để Cargo chạy binary debug riêng, không đụng bản release. Mỗi cảnh tự tạo một thư mục con tuyệt đối **chưa tồn tại**, không đăng nhập. Quan sát rồi thoát hẳn bằng Ctrl+Q trước cảnh sau. Nếu thiếu desktop, ghi BLOCKED, không coi headless là PASS giao diện.

```powershell
foreach ($scene in @('search','attachment','cards','settings')) {
    foreach ($theme in @('light','dark')) {
        $dir = Join-Path $base ("ui-" + [guid]::NewGuid())
        rustup run 1.100.1 cargo run --locked --target $target --no-default-features --features lite,testkit-ui-preview --bin TestKitFixture -- --preview-ui $dir $scene $theme 1080 700
        if ($LASTEXITCODE) { throw "$scene/$theme" }
    }
}
```

- **P0:** `search` phải tô tin thứ hai trong hai tin trùng chữ, giữ nháp B, không mang tệp A sang B. Fixture kiểm cả đổi hội thoại qua hàm popup, không chứng minh popup Windows thật. `attachment` hiển thị tệp và nháp mẫu; thử chuyển A → B → A, hủy, không gửi. Chỉ dùng tệp tổng hợp. Kiểm tra nhập tiếng Việt, focus, Ctrl+F, Esc, Enter và Shift+Enter ở ô thử.
- **P1:** `cards` có tên và mô tả, tên dài xuống dòng, thẻ thiếu tên không có nút sao chép. Kiểm tra sao chép tên trên clipboard thử trống. `settings`: chữ, viền, nút không bị cắt. Quan sát thêm ở cửa sổ hẹp và 100/125/150% trên desktop thử đã cấu hình; ghi mức thực, không đổi thiết lập máy cá nhân. Cảnh bổ sung hợp lệ: `chat`, `toast`, `image`, `call`. Đây chỉ là giao diện, không phải cuộc gọi thật.
- **Chẩn đoán:** nếu thử Portable, chỉ sau khi A đạt, mở `Start-Process -FilePath $app -WorkingDirectory "$base/Portable" -ArgumentList @('--gui','--data-dir',('"{0}"' -f $profile)) -Wait`. Không quét QR. Thoát hẳn từ khay. Đối chiếu SHA build và hash `$profile/logs/NHEVIO_RUNTIME.md` trước/sau từng lượt. Mặc định tạo hoặc ghi nối; thêm `--no-runtime-log` riêng, rồi thử riêng biến môi trường tiến trình `NHEVIO_RUNTIME_LOG=off` trong shell con: không được tạo hay ghi thêm khi tắt. Khởi động lại mặc định phải ghi tiếp. Công tắc trong app nếu cần đăng nhập chuyển sang C.
- **Mốc hiệu năng nghiên cứu:** ghi riêng thời gian sẵn sàng (<1 giây), CPU idle trung bình toàn máy (<0,1%), Private Working Set chưa đăng nhập 30–60 MiB, sau đăng nhập 50–100 MiB chỉ nếu được phép. Không lấy kích thước ZIP hoặc Private Bytes thế cho Private Working Set. So cùng ASUS, nguồn, DPI, focus, chế độ và pha; ghi cả độ phủ, trung vị, P95 và lần không đạt. Đây không phải chứng nhận tiết kiệm pin.

**Phân biệt chế độ.** GUI TestKit: Express, Standard, Deep; `--advanced` mở bảng nâng cao. CLI trực tiếp trên `TestKit.exe`: `--ci-preflight`, `--ci-automatic`, `--ci-automatic-cancelled`, `--ci-automatic-cancel-after-package`, `--ci-media`, `--ci-full-data`. A chạy bốn chế độ đầu qua đóng gói. Hai ca hủy thành công trả 0 nhưng báo cáo phải là `cancelled`. `--ci-automatic` chạy Deep headless, không đo desktop hay gọi thật. Không có cờ `--standard`. `RUN_TEST.cmd` chỉ chuyển tiếp `--ci-preflight`; cờ khác mở GUI. Không dùng `--offline` cho Nhevio Lite.

## C · Cổng riêng cho người thử và thiết bị được phép

**Mặc định SKIP.** Chỉ người được phép sử dụng tài khoản thử, điện thoại và đích thử riêng mới xác nhận các ca sau. Codex không tự đăng nhập, nhắn, đổi quyền nhóm, gọi, đọc hồ sơ thật hay tiếp cận phần bị giới hạn. Gom thành **một** phiên kiểm tra. Không có quyền cho một thao tác thì để mở ca đó.

1. **P0, cộng đồng:** so cùng vai trò và thời điểm với ứng dụng chính thức, thêm nhóm thường làm đối chứng. So tổng, số ID được phép, hồ sơ có tên, danh sách, gợi ý @, avatar ghép trước/sau làm mới hợp lệ, thu hẹp, tải lỗi, mở lại và đổi tài khoản. Không tự bổ sung ID từ nguồn khác. `GROUP_ROSTER`: tách `input.list_entries/map_entries/sample_entries`, `returned`, `loaded`, `reported`, `displayed`, `coverage`, `fetch`. Danh sách rỗng tường minh khác thiếu trường. Tổng 0 và danh sách rỗng nhưng map còn mục phải là partial, không được hiện người cũ. Tổng 0 và nguồn thống nhất mới là complete. Không có mã riêng phân biệt mọi bất đồng; partial không chứng minh lỗi, quyền hay thiếu người.
2. **P0, dữ liệu:** theo [biên bản](RC10_WINDOWS_VALIDATION.md), phân biệt V2/V1, chờ, tải, hủy, gói muộn, thử lại, ghi, mở lại khi thiết bị thử ngoại tuyến. Đếm tin mẫu bằng ID trong fixture, không suy từ số hội thoại. Hai tin giống chữ khác ID phải còn hai; nhập lại không nhân bản. Tin đi đã thu hồi, tin xóa/hết hạn không được hiện lại nội dung, ảnh hay hành động khi mở lại. Không suy nguyên nhân Android `-1`.
3. **P0, phản hồi muộn:** dùng fixture cho `translation_callback`, `local_history_callback` và tìm toàn cục. Khi đổi chủ, sửa, thu hồi, xóa hoặc hết hạn, bản dịch trả muộn không được gắn sang tin khác hoặc phục hồi nội dung; vẫn chấp nhận yêu cầu đúng. Trang SQLite của nhóm không được nhập vào hội thoại cá nhân trùng ID. Tìm kiếm không hiện lại kết quả SQLite đã cũ khi RAM đã ẩn, sửa hoặc hết hạn. Không gửi nội dung thật để thử dịch.
4. **P0, đích:** nếu có sẵn dữ liệu thử, kiểm tra chuyển qua tìm kiếm, Đã lưu, popup thật, PIN, chuyển phiên, nháp mới trước ACK, tệp chuẩn bị muộn và gửi lỗi. Không lẫn A/B, không ghi đè nháp, không tạo trạng thái thành công giả. Kiểm tra mở tin ngoài trang, khoảng trống, tải tiếp và album. Tệp chờ chỉ trong RAM, tối đa 50 toàn phiên. Không dùng ca thật để thay fixture gây lỗi.
5. **P1:** nhóm lớn cuộn lên xuống, ảnh thu nhỏ, thẻ liên hệ, bản đồ, liên kết, mở/lưu tệp và media. So `image_stages` theo từng lượt để tách cache, HTTP, giải mã, loại hàng chờ. Gọi 1:1, mic/camera và xác nhận phía nhận là các bước cần quyền riêng. Xem [ma trận](FEATURE_COMPLETENESS.md) cho ca chưa phủ.

## D · Setup và kết luận

**VM dùng một lần, không liên quan A–C.** Chỉ khi có pin độc lập và bản RC.9 phục hồi riêng, theo [nghiệm thu cài đặt](INSTALL_WINDOWS.md#nghiệm-thu). Chạy VerifyOnly trước, rồi mới xét build riêng. Kiểm tra lối tắt, GUI, nâng cấp, rollback từ bản sao trước nâng cấp, bảo toàn dữ liệu, NTFS và các lựa chọn gỡ. Không thử Setup trên tài khoản đang dùng. Thiếu VM, pin hoặc quyền: BLOCKED, không thay bằng Wine.

Giao **một biên bản đã lọc** ngoài Git: `SHA nguồn | phiên bản | SHA-256 EXE/ZIP | Windows/MSVC/DPI | chặng | lệnh | exit | đạt/lỗi/bỏ qua | quan sát | bước tiếp`. Không đính kèm ZIP/log thô, QR, ID, tên, số điện thoại, URL, nội dung, đường dẫn cá nhân, DB, khóa hoặc ảnh thật. Bất kỳ P0 lỗi nào chặn nghiệm thu. Chưa thử Windows hay thiết bị phải ghi rõ, không kế thừa kết quả bản cũ. [Cổng phát hành](INSTALL_WINDOWS.md#evidence) vẫn chặn Preview dù tất cả test tổng hợp đạt.

# Nhevio cho Windows 11 x64

Nhevio là bản tùy biến không chính thức của ctdozlite do Nguyễn Huy Khuê phát triển trên nhánh Lite, với ghi công upstream và giấy phép MIT hoặc Apache-2.0. Nhánh làm việc là `lite/implementation` trong fork `huykhue-maker/ctdozlite`. Máy mục tiêu là ASUS Vivobook S16 với Intel Core Ultra 5 125H, RAM 16 GB, SSD 512 GB và Windows 11 Home.

## Phạm vi

- Giữ GUI, phiên đăng nhập QR, nhắn tin cá nhân và nhóm, đồng bộ lịch sử, gửi nhận ảnh và tệp, gọi thoại và video 1:1, thông báo và khay hệ thống.
- Bản Lite biên dịch với `--no-default-features --features lite`. Sync V2 tiếp tục dùng Wasmtime và Cranelift. Giữ Sync V2 cho đến khi có bằng chứng đầy đủ về độ tin cậy của Sync V1 trên dữ liệu được phép dùng.
- TUI, REST/MCP, tác nhân và tích hợp tự động hóa, lịch gửi, xem trước tài liệu trong app và trình cập nhật tự động thuộc Full. Lite giữ thao tác mở và lưu tệp.
- Ưu tiên bảo vệ phiên, RAM thấp, CPU thấp và pin. Giữ nguyên các hành vi giao thức đã xác minh. Chỉ bật tính năng bổ sung khi nó phục vụ trực tiếp phạm vi trên.

## Tiêu chí kiểm chứng

| Hạng mục | Bằng chứng cần có |
| --- | --- |
| Build | Release MSVC AMD64 từ lockfile, đầy đủ license và checksum trong ZIP portable. |
| Bảo mật | Test dữ liệu phiên riêng biệt, tên tệp tải xuống an toàn, ranh giới Full/Lite và rà soát dependency theo đúng target. |
| Chức năng | Kiểm tra fixture và smoke CI. Xác nhận GUI, âm thanh, camera, thông báo và các luồng giữ lại theo [hướng dẫn Windows](docs/lite/RUN_LITE_WINDOWS.md). |
| Tài nguyên | Đo startup, idle/tray, cuộc gọi và sau cuộc gọi. So Working Set, Private Bytes, CPU, Disk I/O và tiến trình con trên cùng máy và điều kiện. [Quy trình đo](docs/lite/BENCHMARK_WINDOWS.md) |

Dung lượng EXE/ZIP là số đo phân phối. Dùng collector trên ASUS để xác nhận lợi ích RAM, CPU và pin. Mọi CI và smoke của dự án dùng fixture hoặc hồ sơ tạm. Không dùng tài khoản Zalo thật, không commit dữ liệu phiên, nội dung chat, ảnh QR hoặc capture thô. Giữ `main` riêng và push các mốc trên `lite/implementation`.

## Phase 4 — Windows TestKit

`TestKit.exe` là công cụ Rust x64 riêng. Quick Test mặc định chạy bản Lite nguyên trạng khi online bằng hồ sơ tạm. Chế độ offline là chẩn đoán bổ sung. Chạy bằng quyền thường và giữ nguyên Execution Policy, Defender, SmartScreen, Registry và power plan.

Gói tích hợp gồm ứng dụng Lite, TestKit, launcher và tài liệu tiếng Việt. TestKit thu cấu hình máy thật và báo cáo hoàn toàn cục bộ theo schema có phiên bản. Người dùng chủ động gửi `AI_HANDOFF.zip`. Chỉ số thiếu nguồn có `null` và lý do. Các chỉ số chưa xác minh được trên ASUS được ghi là giới hạn. [Hướng dẫn TestKit](tools/windows-testkit/README_VI.md)

Full tổng hợp dùng harness riêng để đo dữ liệu SQLite, cuộn hội thoại, ảnh, cache và replay cursor offline. Media H.264 cũng dùng dữ liệu tổng hợp. Real Usage và Comparison yêu cầu người dùng đánh dấu các thao tác. Battery ghi mức xả toàn hệ thống khi có nguồn hỗ trợ.

## Phase 5–6 — Đo phần cứng thật và tối ưu vòng đời

TestKit 1.1 giữ phép đo startup, làm ấm và idle riêng. Phép đo bộ nhớ có nguồn PSAPI nhất quán và worker phụ đọc counter chậm. Báo cáo ghi độ phủ, overhead, median, peak, P95 và độ dốc. Express, Full, Real Usage, So sánh và Đo pin có chặng riêng. Kết quả Real Usage do người dùng xác nhận. So sánh gắn vào cây Zalo được người dùng chọn ở chế độ truy vấn.

Mọi đánh giá RAM, CPU và pin trên ASUS cần kiểm thử lại trên cùng điều kiện. Snapshot hội thoại vẫn dùng schema tương thích và luồng ghi nguyên tử. Media tiếp tục xử lý luồng truyền, còn GUI giữ khung hình có ích cho lần vẽ kế tiếp. [Đối chiếu Phase 5–6](docs/lite/phase-5-6.md)

## Phase 6.1 — TestKit 2.0

Express, Standard và Deep tự chạy kế hoạch theo chặng và xuất một `AI_HANDOFF_ALL.zip`. GUI hiển thị số chặng đã xử lý, kết quả, thời gian, ETA và mẫu tài nguyên mới nhất. Benchmark worker quản lý tiến trình của lượt đo bằng Job Object. Các thao tác cửa sổ dựa trên PID và HWND. Khôi phục từ khay dùng stdin riêng của hồ sơ tạm.

Standard là lựa chọn mặc định. Khi hủy, báo cáo giữ kết quả đã thu và ghi SKIP cho chặng chưa chạy. Real Usage cần xác thực và có người tham gia nên lượt tự động ghi SKIP. Đối chiếu với lượt cũ yêu cầu cùng chế độ, phạm vi và điều kiện phần cứng quan sát được. Báo cáo lượt lỗi hoặc đã hủy chỉ dùng để chẩn đoán.

Harness riêng đo production subsystems với dữ liệu tổng hợp từ 1.000 đến 50.000 tin nhắn. Báo cáo phân biệt cửa sổ Lite, fixture subsystem, codec app-local và số đo cần xác minh trên máy thật. [Hướng dẫn TestKit](tools/windows-testkit/README_VI.md)

## Nhevio Windows x64 Release Candidate

Gói portable có `App/Nhevio.exe`, launcher, DLL app-local, logo, ghi công, giấy phép và manifest SHA-256. Developer TestKit có ZIP riêng với ứng dụng cùng build phục vụ đối chứng. Launcher ứng dụng chọn gốc gói làm thư mục làm việc để tương thích hồ sơ bản trước. Phiên bản hiển thị, ID nội bộ và commit build có mục đích riêng. FFmpeg được người dùng đặt app-local theo hướng dẫn. [Hướng dẫn Windows](docs/lite/RUN_LITE_WINDOWS.md)

Giao diện dùng palette sáng và tối, bố cục đăng nhập thích ứng kích thước cửa sổ và điều hướng có nhãn. Các chế độ Eco, Balanced mặc định và Performance điều chỉnh ngân sách texture và chuyển động. TestKit ghi phần cứng, còn chính sách runtime chỉ sử dụng tín hiệu bộ nhớ và nguồn điện đã có. Nhật ký runtime mặc định ghi các sự kiện và bộ đếm cho phép vào hồ sơ Lite. [Schema nhật ký](RUNTIME_LOG_SPEC.md) [Thiết kế](DESIGN_SYSTEM.md) · [Hiệu năng](PERFORMANCE_BASELINE.md) · [Việc còn xác minh](KNOWN_ISSUES.md)

- Yêu cầu nghiệm thu tiếp theo và phạm vi Self-Diagnostic Log được lưu trong [DEVELOPMENT_REQUIREMENTS.md](DEVELOPMENT_REQUIREMENTS.md).

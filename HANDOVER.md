# Bàn giao Nhevio

<a name="checkpoint"></a>
## Tiếp quản · 13/12/2026

Đối chiếu GitHub `lite/implementation` theo [AGENTS](AGENTS.md), đọc [phạm vi và tiêu chí](PROJECT_SPEC.md#scope). RC.10 đang ở **Preview**, chưa đủ điều kiện phát hành. Giữ nguyên RC.9 và hồ sơ người dùng.

- **Nguồn thành viên** trên nền `d5528c7`. Tự rà soát, 14 ca nhóm và log đạt. A/B Linux debug 5 tiến trình × 128 sự kiện, trung vị tắt 9,68 µs và bật 52,67 µs cho cả lô, ghi đủ mỗi lượt. Xem `GROUP_ROSTER.input` trên Windows. Chưa quy nguyên nhân danh sách thiếu. Không đổi schema hoặc API dịch vụ.
- **Ảnh nhóm** trên nền `b1e3372`. Tự rà soát, ba ca tổng hợp avatar đạt, giữ giới hạn hàng đợi. Chờ thử cuộn Windows theo ma trận. Có thể revert độc lập, cache cũ vẫn đọc được.
- **Tin nhắn** trên nền `50326066` và diff thẻ liên hệ, snapshot, định danh khi nạp lại. Lite đích đạt 85 ca, 2 bỏ qua, 8 invariants đạt. Tự rà soát và xem fixture Xvfb sáng/tối. [Ma trận và nghiệm thu Windows](docs/lite/FEATURE_COMPLETENESS.md) còn mở. Có thể revert mốc này, không đổi schema.
- **Đã triển khai** danh sách thành viên, Dark Mode và chẩn đoán tính đúng tại mốc `7aa6a90`. [Bằng chứng và ca thử RC.10](HANDOVER_HISTORY.md#rc10-evidence).
- **Runtime Log** tại `174636f`. Công tắc [Cài đặt chung → Chẩn đoán](RUNTIME_LOG_SPEC.md) áp dụng khi thoát hẳn và mở lại. Fixture tiến trình riêng tái hiện ghi log dù tắt trước sửa, đạt sau sửa. Linux Lite 453 và Full 511 đạt, mỗi bộ bỏ qua 4 phép đo. Invariants 8/8, Clippy hai cấu hình còn cảnh báo. RustSec ngoại tuyến `9af89d8` báo 0 lỗ hổng, 7 unmaintained, 2 unsound, 5 yanked.
- **Setup Preview** trên nền `2873d1d` và diff [ADR-0005](docs/adr/0005-setup-preview.md). Đã tái hiện regex từ chối phiên bản Preview. Sau sửa, PowerShell 7.4.19 đạt 35 kiểm tra, Linux TestKit 6, invariants 8/8. Kiểm tra index tổng hợp từ chối SKIP, TestKit bị sửa và phát hành Preview. RustSec cùng snapshot cho TestKit báo 0 lỗ hổng và 1 unmaintained.
- **Wine 11 và Inno 7.1.1 x64**, chỉ EXE mẫu. Đã sửa lỗi đọc lối tắt khi cài lại và xung đột quyền liệt kê thư mục. Thử chuyển cấu hình RC.9 → Preview → RC.9, bật tắt lối tắt, chặn đích trùng hồ sơ, đổi vị trí, hạ cấp và ghi đè lối tắt lạ. Gỡ im lặng và Enter ở xác nhận cuối giữ hồ sơ. Hai lần đồng ý xóa Data và giữ tệp ngoài. Fixture cleanup đạt 14 kiểm tra. Không có binary sản phẩm trong lượt này.
- **Windows 11 x64** [biên bản và SHA-256](docs/lite/RC10_WINDOWS_VALIDATION.md) cho bản release Preview từ `c4b14ee057baaaaa5f0593004999eb2c1465f413`. Portable `6417f730dd9ad01a4797ce1d7b4b2f36e7d0fe60633a5e8f3bb7aa6556bd5083`. Lite đạt 474 ca, 4 phép đo chạy riêng đều đạt. TestKit 9 đạt, 2 bỏ qua. Setup x64 chưa ký đã đối chiếu tĩnh. Fixture cleanup đạt 14 ca.
- **Thử có đăng nhập** trên hồ sơ riêng. Lượt đầu 1542152 nhập tin qua V1, Android không hỏi xác nhận. Còn tin và ảnh hiện lại sau khi mở lại có mạng. Hash log giữ nguyên trong phiên tắt. Bản c4b14ee ghi tiếp khi bật lại. Người thử xác nhận vai trò đã tách dòng, ảnh hiện nhưng danh sách thành viên vẫn thiếu. Trên c4b14ee, một lần hết hạn sau khoảng 180 giây, một lần nhận gói sau khoảng 81 giây chờ. Đồng bộ chưa ổn định. Xem [các giới hạn](KNOWN_ISSUES.md).
- **Tiếp theo** giữ mở nghiệm thu chức năng và các mục chưa có bằng chứng. Thử [cài đặt Windows](docs/lite/INSTALL_WINDOWS.md#nghiệm-thu) trong VM dùng một lần, gồm lối tắt, NTFS, migration, rollback và gỡ. Không chạy Setup trên tài khoản đang dùng RC.9. Đã tự rà soát diff, chưa có review độc lập hay phê duyệt phát hành.

[Kho bằng chứng đến 174636f](HANDOVER_HISTORY.md) giữ nguyên nội dung cũ, chỉ mở phần liên quan. Cập nhật trạng thái ở đây theo mốc, nêu SHA hoặc base và diff, môi trường, kết quả, review, điểm còn chờ và bước tiếp theo. Không chép nhật ký cá nhân, không dự đoán SHA.

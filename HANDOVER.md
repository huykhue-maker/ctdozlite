# Bàn giao Nhevio

<a name="checkpoint"></a>
## Tiếp quản · 13/12/2026

Đối chiếu GitHub `lite/implementation` theo [AGENTS](AGENTS.md), đọc [phạm vi và tiêu chí](PROJECT_SPEC.md#scope). RC.10 đang ở **Preview**, chưa đủ điều kiện phát hành. Giữ nguyên RC.9 và hồ sơ người dùng.

- **Đã triển khai** danh sách thành viên, Dark Mode và chẩn đoán tính đúng tại mốc `7aa6a90`. [Bằng chứng và ca thử RC.10](HANDOVER_HISTORY.md#rc10-evidence).
- **Runtime Log** tại `174636f`. Công tắc [Cài đặt chung → Chẩn đoán](RUNTIME_LOG_SPEC.md) áp dụng khi thoát hẳn và mở lại. Fixture tiến trình riêng tái hiện ghi log dù tắt trước sửa, đạt sau sửa. Linux Lite 453 và Full 511 đạt, mỗi bộ bỏ qua 4 phép đo. Invariants 8/8, Clippy hai cấu hình còn cảnh báo. RustSec ngoại tuyến `9af89d8` báo 0 lỗ hổng, 7 unmaintained, 2 unsound, 5 yanked.
- **Setup Preview** trên nền `2873d1d` và diff [ADR-0005](docs/adr/0005-setup-preview.md). Đã tái hiện regex từ chối phiên bản Preview. Sau sửa, PowerShell 7.4.19 đạt 35 kiểm tra, Linux TestKit 6, invariants 8/8. Kiểm tra index tổng hợp từ chối SKIP, TestKit bị sửa và phát hành Preview. RustSec cùng snapshot cho TestKit báo 0 lỗ hổng và 1 unmaintained.
- **Wine 11 và Inno 7.1.1 x64**, chỉ EXE mẫu. Đã sửa lỗi đọc lối tắt khi cài lại và xung đột quyền liệt kê thư mục. Thử chuyển cấu hình RC.9 → Preview → RC.9, bật tắt lối tắt, chặn đích trùng hồ sơ, đổi vị trí, hạ cấp và ghi đè lối tắt lạ. Gỡ im lặng và Enter ở xác nhận cuối giữ hồ sơ. Hai lần đồng ý xóa Data và giữ tệp ngoài. Fixture cleanup đạt 14 kiểm tra. Không có binary sản phẩm trong lượt này.
- **Tiếp theo** thực hiện [nghiệm thu Windows và kiểm tra bằng chứng](docs/lite/INSTALL_WINDOWS.md#nghiệm-thu) với SHA sạch, hash độc lập và VM riêng. Còn thiếu Windows thật, NTFS, migration, rollback bằng DB và binary thật, công tắc qua khay, chữ ký và review độc lập. Đã tự rà soát diff. Không dùng hồ sơ cá nhân.
- **Chưa xác minh** giao diện, số thành viên nhóm thật, khôi phục sau mở lại và đồng bộ trên thiết bị được phép. [Windows local2](HANDOVER_HISTORY.md#local2) nhận gói V1 sau 78,5 giây ở lần thứ ba. Giả thuyết tăng timeout chưa được chứng minh. [Android -1 và các giới hạn](KNOWN_ISSUES.md) còn mở.

[Kho bằng chứng đến 174636f](HANDOVER_HISTORY.md) giữ nguyên nội dung cũ, chỉ mở phần liên quan. Cập nhật trạng thái ở đây theo mốc, nêu SHA hoặc base và diff, môi trường, kết quả, review, điểm còn chờ và bước tiếp theo. Không chép nhật ký cá nhân, không dự đoán SHA.

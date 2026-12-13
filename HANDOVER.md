# Bàn giao Nhevio

<a name="checkpoint"></a>
## Tiếp quản · 13/12/2026

Đối chiếu GitHub `lite/implementation` theo [AGENTS](AGENTS.md), đọc [phạm vi và tiêu chí](PROJECT_SPEC.md#scope). RC.10 đang ở **Preview**, chưa đủ điều kiện phát hành. Giữ nguyên RC.9 và hồ sơ người dùng.

- **Đã triển khai** group roster, Dark Mode và chẩn đoán tính đúng tại mốc `7aa6a90`. [Bằng chứng và ca thử RC.10](HANDOVER_HISTORY.md#rc10-evidence).
- **Runtime Log** tại `174636f`. Công tắc [Cài đặt chung → Chẩn đoán](RUNTIME_LOG_SPEC.md) áp dụng khi thoát hẳn và mở lại. Fixture tiến trình riêng tái hiện ghi log dù tắt trước sửa, đạt sau sửa. Linux Lite 453 và Full 511 đạt, mỗi bộ bỏ qua 4 phép đo. Invariants 8/8, Clippy hai cấu hình còn cảnh báo. RustSec ngoại tuyến `9af89d8` báo 0 lỗ hổng, 7 unmaintained, 2 unsound, 5 yanked.
- **Mốc kế tiếp** hoàn tất [Setup và nghiệm thu Windows](docs/lite/INSTALL_WINDOWS.md). Dùng hồ sơ thử riêng. Không đồng nhất kết quả fixture với Windows thật.
- **Chưa xác minh** giao diện, số thành viên nhóm thật, khôi phục sau mở lại và đồng bộ trên thiết bị được phép. [Windows local2](HANDOVER_HISTORY.md#local2) nhận gói V1 sau 78,5 giây ở lần thứ ba. Giả thuyết tăng timeout chưa được chứng minh. [Android -1 và các giới hạn](KNOWN_ISSUES.md) còn mở.

[Kho bằng chứng đến 174636f](HANDOVER_HISTORY.md) giữ nguyên nội dung cũ, chỉ mở phần liên quan. Cập nhật trạng thái ở đây theo mốc, nêu SHA hoặc base và diff, môi trường, kết quả, review, điểm còn chờ và bước tiếp theo. Không chép nhật ký cá nhân, không dự đoán SHA.

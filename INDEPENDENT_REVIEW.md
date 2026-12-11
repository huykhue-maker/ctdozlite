# Kiểm toán độc lập Nhevio

Ảnh chụp mã nguồn là `f2eb1b567060f5c3262f24cc24bc6af1172feab2` của `lite/implementation`. Kiểm toán chạy trên `review/independent` với Rust 1.100.1. Dữ liệu kiểm thử đều tổng hợp.

## Mốc 1 — phạm vi và phát hiện ban đầu

| Ưu tiên | Khu vực | Quan sát |
| --- | --- | --- |
| Cao | SQLite | Đường lưu snapshot dùng `BEGIN` thủ công và trả lỗi `COMMIT` trước khi dọn giao dịch. Đang kiểm tra khả năng tiếp tục ghi trên cùng kết nối. |
| Trung bình | TestKit | Peak trong báo cáo lấy cả mẫu chỉ đo được một phần cây tiến trình, dù thống kê bộ nhớ theo pha có lọc độ phủ. Đang chuẩn bị fixture đo thiếu có kiểm soát. |
| Cần xác minh | Reconnect và Sleep/Wake | Vòng socket có ping và backoff. Kiểm tra riêng thời hạn kết nối, nhận phản hồi và chuyển trạng thái khi đường truyền ngừng mà socket còn mở. |

RustSec trên snapshot `9af89d8dc6de67777f9d58b78106c8add835ea2b` ghi nhận 0 advisory dạng vulnerability trong hai lockfile. Cargo audit chạy ngoại tuyến, chưa kiểm tra yanked. Lockfile ứng dụng còn 7 cảnh báo unmaintained và 2 unsound. TestKit còn 1 cảnh báo unmaintained. Sẽ đối chiếu cảnh báo với cây Windows x64 normal/build trước khi kết luận phạm vi áp dụng.

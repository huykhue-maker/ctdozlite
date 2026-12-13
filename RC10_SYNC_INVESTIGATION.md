# RC.10 · Kiểm chứng độ tin cậy đồng bộ

Mốc xuất phát `d36f249` trên `lite/implementation`. Dữ liệu mới là JSON tổng hợp, máy chủ loopback, SQLite tạm hoặc trong bộ nhớ. Không dùng tài khoản, khóa, gói hay nội dung thật. Không có bằng chứng giải thích mã Android `-1`. Chưa phải bản phát hành.

## Ma trận bằng chứng

| Vấn đề | Dấu hiệu trước khi sửa | Thay đổi và phép kiểm chứng | Giới hạn |
| --- | --- | --- | --- |
| Android Preview 3 | Gói lỗi lúc khởi động, sau đó lượt thủ công đi qua V2 im lặng, V1 chấp nhận và hai mã -1. Không có gói mới trong lượt | [Quan sát tại 3954fc88](HANDOVER.md). Giữ hai tiền tố ZDB4 đã có bằng chứng, kiểm tra XZ, mở lại và nhập lần hai bằng sync_v1_key_regressions | Không suy ra điện thoại đã hiện yêu cầu hoặc trình đọc ZDB4 gây lỗi |
| Thử lại V1 | Lưu dấu URL trước khi tải chặn lần nhận lại | f96a374 tách giữ chỗ và thành công. sync_protocol_regressions kiểm tra thử lại, trùng và đổi tài khoản | Không tự phát lại yêu cầu |
| Vòng đời V1 và khởi động (11) | Cùng khóa RSA cho nhiều lượt, sự kiện cũ có thể thay kết quả | 810b452 dùng kênh theo lượt. Rà lại transfer_after_login chỉ lưu khóa tạm và xếp server_refresh, không có ủy quyền nhập. Giữ bỏ qua gói ngoài lượt. Ca v1_startup_package và correlated_controls kiểm tra hủy, nhận lại và lịch sử ban đầu | Chưa có định danh theo lượt trên gói V1. Không chứng minh được tương thích mọi luồng khởi động trên thiết bị |
| Chẩn đoán V1 | Lỗi chung làm mất bước và số dòng đã ghi | d36f249 tách 8 bước. Ép lỗi ở dòng 257 rồi thử lại cho 256, 1, 0 dòng mới | Chỉ kiểm chứng ngoại tuyến |
| Định danh (6) | upload_batch không có syncId vẫn mang giá trị tự tạo | rc10_sync kiểm tra thiếu, xung đột và giữ nguyên ID. Phản hồi V2 phải có ID trùng chính xác | Không đoán ID từ phiên hiện tại |
| Phong bì và con trỏ (7) | data.data có một điều khiển nhưng bộ đọc trả 0. Phong bì xung đột vẫn chọn mốc 99 | rc10_sync kiểm tra con trỏ WS, lp_chat và lp_control. Đọc cùng lớp, giữ mốc khi trang hỏng hoặc mơ hồ. WS chuyển trang cho kênh trước khi lưu mốc. Trình đọc không xử lý điều khiển giữ mốc trang hỗn hợp | Việc chuyển cho kênh không phải cam kết ghi SQLite. Trang hỏng lặp lại có thể cần kết nối lại |
| GET rồi gửi tiếp (8) | Với 403, máy chủ thử nhận 2 yêu cầu V1. Mã cũ bỏ qua lỗi nghiệp vụ và V2 còn lặp GET trước POST | rc10_sync dùng loopback 403 và mã nghiệp vụ 429 cho cả hai đường. Mỗi ca chỉ có một GET, giữ lỗi có kiểu. Giữ nguyên đường dẫn, mã hóa và dữ liệu yêu cầu | Không có bằng chứng an toàn để gửi lại thao tác khởi tạo khi kết quả chưa rõ |

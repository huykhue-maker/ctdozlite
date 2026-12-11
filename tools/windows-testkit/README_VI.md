# Nhevio Windows x64

Giải nén hết ZIP vào một thư mục có quyền ghi và mở **START_NHEVIO.cmd**. Launcher dùng gốc thư mục đã giải nén làm hồ sơ mặc định. Danh sách checksum nằm trong `SHA256SUMS.txt`, còn commit build nằm trong `App/VERSION.txt`. Tệp `App/RUN_LITE_WINDOWS.md` hướng dẫn dùng hồ sơ cũ, đặt FFmpeg cạnh ứng dụng và kiểm tra trên laptop.

## TestKit 2.0

Mở **TestKit\TestKit.exe** hoặc **RUN_TEST.cmd**, giữ chế độ **Standard** và nhấn **Bắt đầu**. TestKit tự mở Nhevio bằng hồ sơ riêng, kiểm tra vòng đời cửa sổ, chạy dữ liệu tổng hợp và lưu **Reports\AI_HANDOFF_ALL.zip**. Nút **Mở báo cáo** mở dashboard HTML cục bộ. Một lượt mới thay thế ZIP bàn giao sau khi ghi xong. Các dashboard trước vẫn có trong thư mục theo thời điểm.

| Chế độ | Thời gian dự kiến | Dữ liệu SQLite tổng hợp |
| --- | --- | --- |
| Express | 2–3 phút | 1.000 tin |
| Standard | 5–10 phút | 1.000 và 10.000 tin |
| Deep | 20–30 phút | 1.000, 10.000 và 50.000 tin |

Thời gian phụ thuộc máy, tốc độ khởi động và backend video có sẵn. Thanh tiến độ đếm chặng thực sự đã xử lý. ETA là ước tính. **Hủy** dừng phần còn lại, dọn tiến trình thuộc lượt đo và xuất phần đã thu được.

## Phạm vi kiểm thử

- Chặng cửa sổ thao tác trên Lite thật bằng PID, HWND và stdin riêng. TestKit kiểm tra mở, idle, thu nhỏ, vào khay, khôi phục và thoát. Startup ghi cửa sổ đầu tiên và phản hồi vòng lặp thông điệp. TestKit ghi trạng thái crash, timeout và cây tiến trình con. Chặng khay cần Windows desktop tương tác.
- Harness độc lập dùng production SQLite và history pagination, dựng hội thoại và avatar, giải mã ảnh, cắt khung RGBA, mã hóa MP3 và đo vòng đời texture. Mỗi hồ sơ có 512 hội thoại. Ca video H.264 dùng FFmpeg app-local nếu có. Deep thử thêm backend hỗ trợ. FFmpeg không nằm trong ZIP.
- RAM riêng hiển thị Private Bytes. CSV vẫn giữ Working Set và Private Working Set riêng biệt. Giai đoạn sau media đo idle và độ dốc bộ nhớ. Việc giải phóng texture handle được kiểm tra ở harness. Thời điểm driver thực sự trả bộ nhớ GPU chưa có tín hiệu xác minh.
- Chặng mặc định không dùng tài khoản, micro hay camera thật. Fixture kiểm chứng subsystem. Trạng thái máy chủ, đăng nhập, cuộc gọi thật và hiệu năng thực tế trên ASUS cần phép đo riêng.
- Mục **Nâng cao** giữ Real Usage, so sánh cửa sổ Zalo đang chạy, đo pin, collector thủ công và gộp báo cáo cũ. Chỉ dùng tài khoản thử nghiệm trong ca tương tác.

TestKit tạo báo cáo trên máy và chạy bằng quyền thường. Dashboard và ZIP dùng danh sách tệp xuất cố định. Hồ sơ tạm, cache và nhật ký nội dung nằm ngoài ZIP. Scanner phần cứng có timeout riêng. Ca codec hoặc counter thiếu ghi SKIP hoặc dữ liệu trống kèm lý do.

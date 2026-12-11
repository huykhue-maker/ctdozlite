# Zalo Lite Windows x64 TestKit 1.1.0

1. Đối chiếu SHA-256 của ZIP với GitHub Actions. Giải nén vào thư mục có quyền ghi.
2. Nhấp đúp **TestKit\TestKit.exe** hoặc **RUN_TEST.cmd**. Dùng **Express Test** để kiểm tra gói, mở hai lần và quan sát idle trong khoảng 1–3 phút. Dùng **Quick Test online** để đo thêm thu nhỏ, vào khay và khôi phục. Không đăng nhập trong hai lượt này.
3. Khi Quick yêu cầu, nhấp biểu tượng Zalo Lite trong khay để kiểm tra khôi phục. Lite do TestKit mở sẽ nhận yêu cầu Quit từ TestKit qua hồ sơ tạm.
4. Chọn **Mở báo cáo** để xem dashboard. Gửi **Reports\<lượt đo>\AI_HANDOFF.zip**, hoặc chọn nhiều lượt trong danh sách rồi dùng **Gộp báo cáo đã chọn** để tạo **Reports\AI_HANDOFF_ALL.zip**. Giữ Ctrl để thay đổi từng mục.
5. **START_ZALO_LITE.cmd** mở ứng dụng dùng bình thường. **Chạy bộ tự động** chạy liên tiếp Express, cấu hình máy và Media. Media được bỏ qua nếu chưa có FFmpeg.

Quick chạy online bằng hồ sơ tạm. **Offline Test** là chẩn đoán bổ sung sau khi bạn chủ động ngắt mạng. TestKit lưu tại chỗ và chạy bằng quyền người dùng thường. Giữ nguồn điện, độ sáng, refresh rate và tải nền tương đương giữa hai lượt cần so sánh.

## Chọn bài đo

- **Thời lượng** có các mức 1, 3, 5, 10, 20 và 60 phút. Với Quick/Offline, giá trị áp dụng cho idle ổn định. Với Full, giá trị áp dụng cho harness sau Quick. Với So sánh và Đo pin, áp dụng cho mỗi chặng. Express và các chặng ổn định của Real Usage có thời lượng riêng.
- **Real Usage** chỉ dùng tài khoản thử nghiệm. Chọn **Đánh dấu** để bắt đầu. Với thao tác thủ công, chọn lại để kết thúc. Các chặng ổn định tự hết thời gian. **Bỏ qua bước** chuyển sang chặng tiếp theo. **Đo lại bước** lưu mẫu đã đo của lần trước và cho phép bắt đầu lại cùng chặng. Marker ghi người dùng xác nhận, báo cáo vẫn cần đối chiếu kết quả chức năng.
- **So sánh Zalo** dùng một cửa sổ Zalo.exe bạn mở sẵn hoặc mở theo hướng dẫn. Nếu có nhiều cửa sổ thuộc các tiến trình khác nhau, chọn **Tìm cửa sổ Zalo** và chọn PID. Giữ cùng trạng thái chưa đăng nhập, thời lượng, nguồn điện và màn hình. Giá trị startup của bản chính thức để trống khi gắn vào ứng dụng đang chạy. Lượt tương tác theo cặp là tùy chọn. TestKit đọc cửa sổ và cây tiến trình chính thức bằng quyền truy vấn.
- **Đo pin** thử baseline, Lite và Zalo chính thức đang chạy nếu bạn chọn. Chạy trên pin và giữ nguyên màn hình, power plan, độ sáng và tải nền. Mỗi chặng cần ít nhất 15 phút và đủ mẫu tốc độ xả để đạt điều kiện tin cậy. Đây là công suất toàn hệ thống.
- **Media H.264** chạy video tổng hợp 720p. Cài FFmpeg app-local theo tài liệu trong App rồi chọn Media. Backend chỉ có kết quả khi thực sự xử lý đủ frame. So tốc độ, CPU time, GPU và bộ nhớ khi nguồn đo khả dụng. Gói ZIP không chứa FFmpeg.
- **Full synthetic** dùng SQLite, bộ dựng tin nhắn, font tiếng Việt và LRU của ứng dụng với dữ liệu giả. Harness chạy riêng với Lite, mô phỏng replay cursor bằng fixture và có chặng giải phóng texture sau media.

## Đọc báo cáo

- Dashboard ghi thời điểm cửa sổ xuất hiện và thời điểm window message pump đáp ứng. Thời điểm sẵn sàng sau xác thực chưa có phép đo tự động.
- Private Bytes là bộ nhớ riêng đã commit. Working Set của cây có thể đếm lặp trang chia sẻ. Private Working Set đọc cùng thời điểm từ PSAPI EX2 và để trống khi thiếu độ phủ. Bảng từng chặng ghi median, peak, P95 và độ dốc bộ nhớ trên mẫu đủ độ phủ. Quick tách làm ấm khỏi idle.
- CPU một logical core có thể vượt 100%. CPU toàn máy chia theo số logical processors đang hoạt động. CPU trung bình được trọng số theo khoảng thời gian. Cây rất ngắn hoặc cây đã đổi tiến trình cha có thể bị bỏ sót. Các số đo theo tiến trình được ghép theo PID và thời điểm tạo.
- Windows PDH giữ counter I/O hệ thống và page reads. Worker đọc GPU và ghi thời gian thu thập riêng. GPU dùng engine có mức sử dụng cao nhất mà provider quan sát được. Chi phí CPU của provider Windows không nằm trong số đo collector. Transfer I/O bao gồm nhiều loại thiết bị hoặc cache.
- WDDM/codec, nhiệt độ đáng tin cậy, context switches, network và frame counters theo tiến trình vẫn phụ thuộc nguồn hệ thống. Phép thử ổ đĩa ghi tệp tạm 1 MiB rồi đọc lại, nên có ảnh hưởng cache.
- Hồ sơ tạm được loại khỏi các ZIP báo cáo. Trường hợp không thoát bình thường trong Real Usage hoặc So sánh, thư mục hồ sơ có thể được giữ cục bộ để bảo toàn dữ liệu. Kiểm tra lỗi trong dashboard trước khi dọn.
- TestKit dùng manifest Rust riêng. PowerShell 5.1 vẫn dùng được làm collector đối chiếu theo chính sách máy hiện có.

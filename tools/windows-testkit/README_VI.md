# Zalo Lite Windows x64 TestKit 1.0.0

1. So SHA-256 của ZIP tải về với giá trị trong GitHub Actions. Giải nén vào thư mục có quyền ghi.
2. Nhấp đúp **RUN_TEST.cmd** hoặc **TestKit\TestKit.exe**. Chọn **Quick Test online**. Giữ nguồn điện và cấu hình màn hình ổn định. Không đăng nhập trong lượt Quick.
3. Làm theo hướng dẫn trong cửa sổ TestKit khi cần khôi phục Zalo Lite từ khay hoặc thoát bằng Ctrl+Q. Sau lượt đo, chọn **Mở báo cáo**. Để bàn giao, gửi tệp **Reports\<lượt đo>\AI_HANDOFF.zip**.
4. **START_ZALO_LITE.cmd** mở Zalo Lite để sử dụng bình thường. Dữ liệu phiên của ứng dụng dùng thư mục do ứng dụng chọn. Quick Test dùng hồ sơ tạm riêng.

**Offline Test** là chẩn đoán bổ sung sau khi người dùng ngắt mạng. Việc phát hiện adapter offline mang tính xác nhận cục bộ. Quick online dùng ứng dụng nguyên trạng và có thể kết nối máy chủ khi mở GUI. TestKit chỉ ghi tại chỗ. Chạy bằng quyền người dùng thường. Các tệp thực thi thử nghiệm có thể hiển thị trạng thái chưa ký số trong Windows.

## Đọc báo cáo

- Startup là thời gian đến cửa sổ chính đầu tiên. Lần mở với hồ sơ mới và lần mở lại có định nghĩa riêng. Đây là phép đo cửa sổ, chưa phải thời gian tải đầy đủ hội thoại.
- Private Bytes là bộ nhớ riêng đã commit. Tổng Working Set của cây có thể đếm lặp trang chia sẻ. CPU theo một logical core có thể vượt 100%. CPU toàn máy chia theo số logical processors đang hoạt động. P95 dùng nearest-rank trên các mẫu có dữ liệu, trung bình được trọng số theo khoảng thời gian.
- Job Object giới hạn thu thập và dọn dẹp vào cây do TestKit mở. Tiến trình rất ngắn có thể biến mất giữa hai mẫu. Transfer I/O của tiến trình bao gồm nhiều loại thiết bị hoặc cache. GPU dùng engine quan sát cao nhất khi provider Windows có dữ liệu.
- Runtime báo null khi nguồn đo thiếu. Lớp hiệu suất Windows giúp nhận biết CPU hybrid. Nhãn P/E/LP cần nguồn xác minh riêng. DXGI cung cấp dung lượng GPU và mức hỗ trợ D3D11, còn WMI có thể xác minh bus ổ đĩa. WDDM/codec, nhiệt độ đáng tin cậy, context switches, network và frame counters theo tiến trình vẫn giới hạn. Phép đo ghi tệp tạm 1 MiB và đọc lại có ảnh hưởng cache.
- Dashboard so lượt trước khi các trường cấu hình và chế độ khớp. Hãy giữ tải nền và nguồn điện tương đương. Một lượt ngắn chỉ cho dấu hiệu tăng bộ nhớ sơ bộ.
- **Media H.264** chạy fixture video tổng hợp 720p. Cài FFmpeg app-local theo tài liệu trong App, rồi chọn Media. Công cụ thử software, QSV, D3D11VA và Media Foundation khi backend tương ứng thực sự xử lý đủ số frame. Kết quả so throughput và CPU time, kèm GPU và bộ nhớ khi đo được. Dữ liệu một lượt không đủ kết luận về pin. Gói chỉ chứa TestKit và Zalo Lite, FFmpeg được cài riêng.
- **Real Usage** mở hồ sơ tạm. Chỉ dùng tài khoản thử nghiệm. Dùng **Đánh dấu** trước và sau mỗi kịch bản để ghi thời điểm, hoặc chọn **Bỏ qua bước**. Công cụ không gửi tin hay gọi hộ người dùng. Hồ sơ của lượt đo nằm ngoài ZIP bàn giao và được dọn khi kết thúc.
- **So sánh Zalo** tìm EXE chính thức ở các thư mục cài phổ biến. Tự đóng cả hai ứng dụng, xác nhận cùng trạng thái chưa đăng nhập và làm theo hướng dẫn để đo startup và 60 giây idle mỗi bên. Báo cáo tạo `COMPARISON.csv` khi cả hai lượt đủ mẫu và điều kiện quan sát khớp. Dung lượng trong bảng là kích thước EXE. Có thể chọn chạy cặp thao tác Real Usage bằng tài khoản thử nghiệm trên cả hai. CSV chỉ ghép bước đã xác nhận hoàn tất, có thời lượng gần nhau và điều kiện quan sát khớp.
- **Đo pin** thử baseline, Lite và Zalo chính thức nếu phát hiện được. Chạy trên pin và giữ nguyên màn hình, power plan, độ sáng và tải nền. Mỗi pha đủ hạn đo 15 phút. Khi thiếu counter tốc độ xả, đổi nguồn hoặc dừng sớm, kết quả ghi độ tin cậy thấp. Tốc độ xả và CPU đo ở phạm vi hệ thống.
- **Full synthetic** chạy Quick rồi mở harness offline trong khoảng 20 phút. Harness dùng SQLite và cache của ứng dụng với tin nhắn tổng hợp, ảnh PNG tự tạo, chuyển hội thoại, cuộn danh sách và replay cursor khi mô phỏng reconnect. Giai đoạn sau media giải phóng texture, sau đó đo idle. Đây là workload tổng hợp riêng, các mẫu được gắn nhãn tách với ứng dụng Lite nguyên trạng.

TestKit dùng ứng dụng Rust riêng. Ứng dụng Lite không kéo dependency của TestKit. PowerShell 5.1 có collector đối chiếu tùy chọn, chạy riêng theo hướng dẫn trong repo và chính sách máy hiện có.

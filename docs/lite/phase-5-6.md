# Phase 5–6

## Đối chiếu bảy lượt đo Phase 4 trên ASUS

Đọc BENCHMARK.json, HARDWARE.json, METRICS.csv, ERRORS.log và SUMMARY.md trong cả bảy gói. Các gói cùng dấu vân tay ứng dụng. Có 892 mẫu gồm Quick 57, Full 652, Real Usage 134 và Comparison 49. Hardware, Media và Battery không có mẫu quá trình. Media thiếu FFmpeg. Ba chặng Battery được bỏ qua. Tệp thô được giữ ngoài Git.

Hồ sơ phần cứng xác nhận S5606MA, Core Ultra 5 125H (14 nhân, 18 luồng), Intel Arc driver 32.0.101.6127, RAM 16 GB theo mô-đun, NVMe, màn hình 3200×2000 ở 120 Hz và 180%, Windows build 26300, AVX2/AES/FMA và hai lớp hiệu suất CPU. Nguồn API chưa phân biệt được LP E-core. Cả bảy lượt ghi trạng thái dùng pin. WMI báo dung lượng thiết kế 75,002 Wh và sạc đầy 61,251 Wh. DXGI xác nhận mức hỗ trợ D3D11. Không có phép đo backend codec hoặc nhiệt độ đủ căn cứ.

| Phép đo | Kết quả đối chiếu |
|---|---|
| Kích thước EXE ghi trong Comparison | 55.239.168 byte |
| Cửa sổ đầu tiên trong các bước mở thành công | 38–108 ms, bao gồm lần mở ấm và lượt tương tác |
| Quick idle, median Private Bytes / Working Set / Private Working Set | 81,48 / 129,44 / 51,07 MiB |
| Quick idle, CPU toàn máy theo thời lượng | 0,369% |
| QR login trong Comparison, peak Private Bytes | 228,97 MiB |
| Truyền ảnh, peak Private Bytes | 266,14 MiB |
| Real Usage, peak Private Bytes / Working Set / Private Working Set | 291,92 / 353,27 / 183,22 MiB |
| Real Usage, CPU toàn máy theo thời lượng | 0,957% |
| Real Usage minimize, CPU toàn máy theo thời lượng | 3,415%, 13 mẫu, marker 25,5 giây |
| Real Usage restore, Private Bytes ở mẫu cuối | 288,93 MiB, sau marker 7,6 giây |
| Collector Phase 4, thời gian lấy mẫu median / lớn nhất | 1.566 / 4.539 ms |

Năm mẫu có Private Working Set vượt Working Set. Collector cũ nối Working Set từ PSAPI với Private Working Set dạng formatted của WMI theo PID. Đó là hai thời điểm lấy mẫu độc lập. Dữ liệu gốc cho thấy sai lệch kiểm tra chéo, nhưng không cho biết nguồn nào sai trong từng mẫu. TestKit 1.1 chỉ lấy hai số từ cùng lần đọc PSAPI EX2 và báo thiếu khi API hoặc độ phủ không đạt. Lần thu nhỏ theo sau lần gọi video. Không có marker xác nhận đã kết thúc cuộc gọi. CPU 3,415% không đại diện cho tray idle hoặc idle sau cuộc gọi. 7,6 giây theo dõi sau restore không đủ để xác định leak hay mức bộ nhớ ổn định.

Full có hai timeout và Comparison có một timeout ở lượt Lite. TestKit cũ chờ người dùng thoát và đếm tất cả thành viên job, kể cả tiến trình chính còn sống. Nhật ký không thể chứng minh tiến trình con bị giữ lại hay thao tác Quit đã được gửi. Mã tray của Lite giữ cửa sổ chính ở trạng thái iconic với style tool window và vùng rỗng. Điều kiện cửa sổ phải biến mất của TestKit cũ bỏ sót trạng thái này. Bản mới nhận dạng theo HWND và PID, tách thoát tiến trình chính khỏi kiểm tra tiến trình con, và gửi yêu cầu Quit qua stdin riêng khi TestKit đã mở Lite bằng hồ sơ tạm. So sánh bản chính thức cũ chỉ có mẫu Lite. Tiến trình mở Zalo chính thức đã kết thúc trước khi TestKit quan sát thấy cửa sổ, chưa đủ dữ liệu để xác định single-instance hay launcher.

Dùng lại cùng nguồn pin, màn hình và gói EXE đã nhận dạng khi đối chiếu. Chạy Quick/Express trước, sau đó chạy Real Usage với các chặng riêng cho ổn định sau đăng nhập, sau media, khi đang gọi và sau cuộc gọi. Phiên ngắn dùng cho chẩn đoán. Mục tiêu 70/150 MiB Private Bytes và mức tiêu thụ điện của ASUS cần phép đo mới.

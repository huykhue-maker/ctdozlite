# Benchmark trên ASUS Vivobook S16

Dùng PowerShell 5.1 có sẵn trên Windows 11 hoặc PowerShell 7. Chạy dưới tài khoản thường. Script chỉ đọc CIM và thông tin tiến trình, chạy EXE do người dùng chỉ định khi dùng chế độ Launch, và ghi CSV/JSON vào thư mục kết quả. Dùng nhãn ngắn như `official`, `upstream` hoặc `lite`.

## Chạy collector

Khởi động nguội và ấm dùng cùng lệnh. Với lượt nguội, reboot, chờ máy ổn định và mở client lần đầu. Với lượt ấm, thoát hết client cùng các tiến trình con rồi mở lại với hồ sơ đã có. Lặp ít nhất 5 lượt theo từng điều kiện, giữ cùng DPI, nguồn điện, mạng và app đang chạy.

```powershell
.\scripts\benchmark-windows.ps1 -Executable 'C:\Apps\ctdozlite\ctdozlite.exe' -Label upstream -Scenario Startup -DurationSeconds 10
```

`StartupMs` là thời gian launch đến khi root process có main window handle, poll 20 ms từ launch. Trường này để trống nếu launcher chuyển sang PID khác, nếu cửa sổ chưa xuất hiện trong thời hạn, hoặc ở chế độ Attach. Khởi động đủ dữ liệu và sẵn sàng tương tác là mốc riêng cần ghi từ bài test. Dùng EXE client thay cho updater/launcher nếu có thể.

Với idle hoặc tray, mở client trước, lấy PID chính trong Task Manager → Details → PID, rồi chạy. Với Zalo nhiều tiến trình, lấy PID cha của client hiện hành. Để đo tray, thu nhỏ trước khi lấy mẫu.

```powershell
.\scripts\benchmark-windows.ps1 -ProcessId 1234 -Label upstream -Scenario Idle -DurationSeconds 600 -IntervalSeconds 2
.\scripts\benchmark-windows.ps1 -ProcessId 1234 -Label upstream -Scenario Tray -DurationSeconds 600 -IntervalSeconds 2
```

Để so trước/trong/sau cuộc gọi, mở console cạnh client. Chờ ít nhất 60 giây đầu. Bấm **C** trong console ngay trước khi kết nối cuộc gọi và **E** ngay sau khi kết thúc. Lấy thêm ít nhất 60 giây sau gọi. Marker có độ trễ tối đa khoảng một chu kỳ lấy mẫu khi console nhận phím. Chọn thời lượng đủ để ghi trọn ba pha; JSON có `CallMarkersComplete`.

```powershell
.\scripts\benchmark-windows.ps1 -ProcessId 1234 -Label upstream -Scenario Call -DurationSeconds 840 -IntervalSeconds 2
```

Dùng cùng độ dài và kịch bản thoại/video, có thiết bị thật và tài khoản thử nghiệm. So thời gian giải phóng child process FFmpeg, Working Set, Private Bytes và handle count sau 1/5 phút từ CSV. Lượt 8–24 giờ và lượt chạy cùng Inventor/TIA nên dùng chu kỳ 5–15 giây để giảm ảnh hưởng collector.

## Dữ liệu và giới hạn phép đo

| Trường | Ý nghĩa |
|---|---|
| Working Set, Private Bytes | Byte resident và private committed của cây tiến trình quan sát được, lấy theo mẫu. Working Set cộng giữa các tiến trình có thể tính trùng trang chia sẻ. |
| Peak RAM | Đỉnh tổng Working Set và Private Bytes đã lấy mẫu theo pha. `LargestLifetimePeakWorkingSetBytes` là đỉnh của từng tiến trình lớn nhất, có thể bao gồm thời điểm trước lúc attach. |
| CPU trung bình | Delta CPU time của các PID nhận diện ổn định, chia thời gian quan sát và số logical processors. 100% là toàn máy. Mẫu và khoảng lấy trung bình có số PID quan sát để đánh giá độ phủ. Tiến trình rất ngắn giữa hai mẫu có thể bị thiếu. |
| Threads/Handles | Tổng tại từng mẫu và peak theo pha. Có thể thiếu tiến trình chạy quyền cao hơn hoặc đã thoát. |
| Disk I/O | Delta bộ đếm physical disk `_Total` ở mức máy. Bao gồm ứng dụng khác và collector. `ProcessIoRead/WriteBytesDelta` là transfer counters của tiến trình, có thể gồm cache, network và thiết bị. Dữ liệu thiếu để trống hoặc null. |
| Startup | Mốc cửa sổ chính trên PID gốc. Hồ sơ đăng nhập, cửa sổ startup kiểu helper và hệ thống tải nền ảnh hưởng phép đo. |
| PreCall/Call/PostCall | Các pha theo marker. Interval giao ranh pha không được đưa vào delta CPU/I/O của pha mới. |

Cây tiến trình gắn PID và thời điểm tạo để giảm nhầm PID tái sử dụng. Script tiếp tục đo con đã quan sát khi cha thoát. Helper khởi động ngoài cây hoặc tiến trình đã bị reparent trước khi được thấy có thể không gán được. Dùng điều kiện như nhau giữa các lượt và ghi chú thiếu coverage. Không dùng sụt Working Set tức thời để kết luận giảm private memory.

Mỗi lượt tạo thư mục riêng dưới `benchmark-results`, gồm `samples.csv` và `summary.json`, timestamp UTC. Script xuất metric/nhãn, không xuất đường dẫn EXE, command line, PID, tên tài khoản, session hay nội dung chat. Chỉ chia sẻ hai file này sau khi xem nhãn. Ghi riêng checksum build, kịch bản, nguồn điện và driver nếu cần đối chiếu. [Script benchmark](../../scripts/benchmark-windows.ps1)

Đã smoke trên Windows PowerShell 5.1 với cây tiến trình tổng hợp và bộ đếm disk thật của runner. Kịch bản startup có cửa sổ, marker cuộc gọi và so sánh giữa ba client chờ thử trên ASUS. [Kết quả smoke](https://github.com/huykhue-maker/ctdozlite/actions/runs/48749377506)

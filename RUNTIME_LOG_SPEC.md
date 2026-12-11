# Nhevio Runtime Log

Nhevio Lite tự ghi `logs/NHEVIO_RUNTIME.md` trong hồ sơ dữ liệu đã chọn. Trên Windows portable mặc định là `App\logs\NHEVIO_RUNTIME.md` nếu thư mục EXE ghi được. Một hồ sơ đã lưu, `--data-dir` hoặc thư mục dự phòng của người dùng có thể đổi vị trí. Chạy `App\Nhevio.exe --print-data-dir` trong Command Prompt để xem thư mục chính xác. Lệnh này không khởi chạy GUI.

Thêm `--no-runtime-log` vào tham số mở ứng dụng hoặc đặt `NHEVIO_RUNTIME_LOG=off` trong môi trường của tiến trình để tắt. `NHEVIO_RUNTIME_LIMIT_MIB` chấp nhận số nguyên 1–512, mặc định 64 MiB. Log chỉ lưu cục bộ. Đóng ứng dụng trước khi sao chép hoặc xóa để lấy cả batch cuối. Khi đang chạy, có thể sao chép bản ghi đã được ghi xuống đĩa. File được mở lại theo lô, nên nếu xóa thành công, lần ghi kế tiếp tạo lại header. Khi đạt giới hạn, writer ghi `LOG_LIMIT_REACHED` nếu còn chỗ rồi dừng thêm hàng. Sau khi sao lưu, xóa file để thu thập tiếp. File cũ `diagnostics.ndjson` không được nhập.

## Schema 1 và instrumentation 1

Mỗi dòng JSON hoàn chỉnh gồm `unix_ms` (UTC epoch, millisecond), `event`, `session_id` (16 chữ số hex ngẫu nhiên theo phiên), `build_commit`, `product_version`, `subsystem` và `data`. Markdown đầu file chứa build identity và hướng dẫn AI. Khi commit hoặc version đổi, writer thêm đoạn nhận diện mới. Link nguồn và tài liệu bất biến theo commit. Nếu Git không xác định được SHA, record ghi `unavailable`. Build timestamp dùng `SOURCE_DATE_EPOCH` hợp lệ, nếu không dùng UTC của lúc build script chạy. Checkout CI là nguồn có thể tái lập. Bản tự biên dịch có thể chứa thay đổi cục bộ.

Reader đọc từng dòng và chỉ giữ object đúng schema có newline. Bỏ Markdown, dữ liệu lỗi định dạng, dòng cuối rách và dòng có hậu tố `[incomplete]`. So sánh theo commit, session và trạng thái. Thời gian thao tác đo bằng monotonic clock. Nhiều span có thể chồng lên nhau. Bản ghi event hàng đợi có `data.elapsed_session_us` từ lúc logger được khởi tạo sau khi khóa hồ sơ. Các mẫu và aggregate có timestamp của thời điểm writer tạo hàng.

- `OPERATION_COMPLETE` gồm operation cố định, ID kỹ thuật cục bộ trong phiên, parent tùy chọn, `duration_us`, `ok` và `items`. Ý nghĩa items tùy operation. ID không chứa thông tin tài khoản. Không đo CPU theo từng span.
- `RESOURCE_SAMPLE` ghi số đo tiến trình Nhevio, số supervisor codec do app sở hữu và ngữ cảnh `profile_code` (0 chưa xác định, 1 Eco, 2 Balanced, 3 Performance), `on_ac`, `memory_load_pct` và `idle`. Idle là trạng thái minimize, tray hoặc cửa sổ mất focus. CPU chia theo khoảng thời gian thực giữa hai mẫu: một logical core bận toàn kỳ là 100% trên thang `cpu_one_logical_pct`; `cpu_machine_pct` chia thêm số logical processor từ mọi nhóm Windows. Mẫu đầu không có phần trăm CPU.
- `AGGREGATE` gồm count/total/mean/max theo microsecond và tổng volume cho GUI, drain, texture và Wasmtime. Histogram GUI có cận trên 2/4/8/16/32/64/128 ms và một bucket lớn hơn 128 ms. P50 và P95 cần ít nhất 20 giá trị. P99 cần ít nhất 100. Giá trị là cận trên bucket chứa nearest rank. Nếu percentile nằm trong bucket mở hoặc mẫu thiếu, giá trị là `null`. Bộ đếm atomic có thể qua ranh giới kỳ đo theo thứ tự khác nhau. Dùng histogram và số đếm để đối chiếu.
- `ANOMALY` là tín hiệu điều tra, có cooldown 300 giây giữa các bản ghi. Ngưỡng hiện tại là ít nhất tám lần GUI đạt budget giữa hai mẫu hoặc CPU tiến trình ≥5% toàn máy qua hai mẫu idle. Không thay đổi chính sách hiệu năng.
- `PANIC_OBSERVED` là hook Rust đã quan sát một panic. Panic có thể được bắt và ứng dụng tiếp tục. `CRASH_DETECTED` là một lần thoát GUI lỗi kèm panic đã quan sát. `ABNORMAL_TERMINATION` cho biết log phiên trước thiếu `SHUTDOWN_COMPLETE`, không quy nguyên nhân. Bản ghi cuối do logger tạo theo cơ chế best effort. Mất điện, kill hoặc lỗi ổ đĩa có thể mất cả batch.

Hai mốc GUI có phạm vi riêng. `FIRST_WINDOW_VISIBLE` đánh dấu callback GUI đầu tiên làm mốc gần đúng. `APPLICATION_READY` đánh dấu callback chính đầu tiên không bị bỏ. Đây là thời điểm phần UI hoàn tất, không xác minh đã đăng nhập, hoàn tất đồng bộ hoặc Windows compositor đã trình bày khung hình.

## Nguồn và giới hạn

| Chỉ số | Nguồn và phạm vi |
| --- | --- |
| Windows build, display và CPU | RtlGetVersion, EnumDisplaySettingsW của màn hình chính và chuỗi CPUID x64. Không có khóa Registry hay thông tin thiết bị định danh. |
| Pin/RAM | GetSystemPowerStatus, GlobalMemoryStatusEx và số logical processor có sẵn cho tiến trình. Chỉ số phần trăm model pressure là memory load hệ thống. |
| Private Bytes / Working Set / page faults | PSAPI PROCESS_MEMORY_COUNTERS_EX, byte và số lỗi trang cộng dồn. Working Set có thể chứa trang chia sẻ. Page faults gồm loại mềm và cứng. Private Working Set chưa có. |
| CPU / handles / I/O | GetProcessTimes (100 ns), GetProcessHandleCount, GetProcessIoCounters. Read/write transfer counts và operations cộng dồn theo process, có thể gồm thiết bị hoặc I/O ngoài ổ đĩa. |
| GUI | Wall time của callback, drain UI và gọi upload texture. GUI count là số callback. Queue budget hits là proxy backlog, chưa có depth. Byte texture là ước tính RGBA ở lớp ứng dụng. |
| Codec | Số supervisor streaming đang sống. Chưa gộp bộ nhớ hoặc CPU cây tiến trình. Cleanup ghi số supervisor còn lại sau chờ khi ứng dụng thoát. |
| Unavailable | Nhật ký chưa lấy GPU/driver/backend, VRAM/engine, codec capabilities, storage type, DPI, P/E/LP, thread count, system commit, IO disk riêng, hard fault theo loại, wakeups, context switch, CPU/RAM tiến trình con hoặc điện năng. Dùng Developer TestKit khi phép đo tồn tại ở collector riêng. |

Writer dùng một luồng trong tiến trình, queue tối đa 256 records và tối đa khoảng 5 giây gom các record thường khi có việc. Critical có thể thay mục thường lúc queue đầy. Producer không đợi khóa hoặc ổ đĩa. Dropped counters là số bản ghi bị bỏ ở queue và không đếm lỗi ghi đĩa. Mẫu đầu, các điểm cách khoảng 60 giây hoạt động hoặc 300 giây idle và lần thoát tạo snapshot. Tệp dùng tối đa 8 KiB đuôi để nhận diện kết thúc. Không fsync mỗi dòng. Nếu tệp hay thư mục lỗi, writer tiếp tục vòng đời mà không chặn GUI.

Header lấy dữ liệu kỹ thuật từ build và API hệ thống. Runtime records chỉ nhận enum, số và cờ. Không đưa thông tin chat, đăng nhập, tên hoặc đường dẫn riêng, clipboard, payload, raw error, dump, hoặc dữ liệu cuộc gọi. Không có truyền dữ liệu. [Ánh xạ mã nguồn](OBSERVABILITY_MAP.md)

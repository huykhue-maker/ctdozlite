# Nhevio Runtime Log

Nhevio Lite tự ghi `logs/NHEVIO_RUNTIME.md` trong hồ sơ dữ liệu đã chọn. Windows portable khi mở từ launcher mặc định ghi `logs\NHEVIO_RUNTIME.md` cạnh `START_NHEVIO.cmd` nếu thư mục gói ghi được. Một hồ sơ đã lưu, `--data-dir` hoặc thư mục dự phòng của người dùng có thể đổi vị trí. Chạy `App\Nhevio.exe --print-data-dir` trong Command Prompt để xem thư mục chính xác. Lệnh này không khởi chạy GUI.

Trong Lite, chọn **Cài đặt chung → Chẩn đoán → Ghi nhật ký Runtime Log trên máy**. Trạng thái phiên hiện tại hiển thị riêng. Thoát hẳn từ khay rồi mở lại để áp dụng. Công tắc lưu theo hồ sơ (`app_settings.json`, `runtime_log_enabled`). Thiếu tệp hoặc trường dùng mặc định bật. Nếu đọc tệp hoặc phân tích tùy chọn thất bại, phiên đó không mở writer. Tắt không xóa log cũ và chỉ áp dụng cho Runtime Log.

Các cách tắt cho tiến trình luôn được ưu tiên, không đổi tùy chọn đã lưu. Thêm `--no-runtime-log` vào tham số mở ứng dụng hoặc đặt `NHEVIO_RUNTIME_LOG=off` trong môi trường của tiến trình để tắt. `NHEVIO_RUNTIME_LIMIT_MIB` chấp nhận số nguyên 1–512, mặc định 64 MiB. Log chỉ lưu cục bộ. Đóng ứng dụng trước khi sao chép hoặc xóa để lấy cả batch cuối. Khi đang chạy, có thể sao chép bản ghi đã được ghi xuống đĩa. File được mở lại theo lô, nên nếu xóa thành công, lần ghi kế tiếp tạo lại header. Khi đạt giới hạn, writer ghi `LOG_LIMIT_REACHED` nếu còn chỗ rồi dừng thêm hàng. Sau khi sao lưu, xóa file để thu thập tiếp. File cũ `diagnostics.ndjson` không được nhập.

## Schema 1 và instrumentation 2

Mỗi dòng JSON hoàn chỉnh gồm `unix_ms` (UTC epoch, millisecond), `event`, `session_id` (16 chữ số hex ngẫu nhiên theo phiên), `build_commit`, `product_version`, `subsystem` và `data`. Markdown đầu file chứa build identity và hướng dẫn AI. Mỗi STARTUP_BEGIN có snapshot môi trường. Khi commit hoặc version đổi, writer thêm đoạn nhận diện mới. Tài liệu được tham chiếu tương đối theo commit, không cần ghi URL, tên người hay tên nhánh. Không sửa lại phần đầu của tệp cũ. Khi diễn giải một log cũ, tài liệu và đường dẫn của bản ghi phải theo SHA của bản đó. Nếu Git không xác định được SHA, record ghi `unavailable`. Build timestamp dùng `SOURCE_DATE_EPOCH` hợp lệ, nếu không dùng UTC của lúc build script chạy. Checkout CI là nguồn có thể tái lập. Source state ghi `clean`, `modified` hoặc `unavailable` cho tệp Git đã theo dõi tại thời điểm build. Khi source state là `modified`, link commit là bản gốc của checkout.

Reader đọc từng dòng và chỉ giữ object đúng schema có newline. Bỏ Markdown, dữ liệu lỗi định dạng, dòng cuối rách và dòng có hậu tố `[incomplete]`. So sánh theo commit, session và trạng thái. Thời gian thao tác đo bằng monotonic clock. Nhiều span có thể chồng lên nhau. Bản ghi event hàng đợi có `data.elapsed_session_us` từ lúc logger được khởi tạo sau khi khóa hồ sơ. Các mẫu và aggregate có timestamp của thời điểm writer tạo hàng.

- `OPERATION_COMPLETE` gồm operation cố định, ID kỹ thuật cục bộ trong phiên, parent tùy chọn, `duration_us`, `ok` và `items`. Ý nghĩa items tùy operation. ID không chứa thông tin tài khoản. Không đo CPU theo từng span.
- Từ RC.10 Preview 3, `server_refresh` ghi lượt cập nhật nền. Chỉ lượt do người dùng yêu cầu mới ghi `phone_sync`. Thao tác này có `ok=false` nếu người dùng dừng, có lỗi tải dữ liệu hoặc bước điện thoại không hoàn tất. `items` đếm tin mới ghi vào SQLite từ các nguồn trong lượt đó, không tính tin nạp lại từ máy. Số này có thể dương dù bước điện thoại thất bại.
- Các pha `sync_v2_batch` ghi thời lượng lô và số insert. `sync_v2_download` ghi thời gian đến cuối response body và byte nhận. `sync_v2_decode` bao gồm khởi tạo Wasmtime nếu cần, giải mã, giải nén và parse, với số phân vùng đã đọc. `sync_v2_transform_persist` gộp biến đổi và việc ghi SQLite, với số insert mới và cờ lỗi ghi. `sync_v2_hydrate` đọc lại dữ liệu cho cache, với số hội thoại. `thread_cache_write` đo snapshot file atomic, với số hội thoại.
- `RESOURCE_SAMPLE` ghi số đo tiến trình Nhevio, số supervisor codec do app sở hữu và ngữ cảnh `profile_code` (0 chưa xác định, 1 Eco, 2 Balanced, 3 Performance), `on_ac`, `memory_load_pct` và `idle`. Idle là trạng thái minimize, tray hoặc cửa sổ mất focus. CPU chia theo khoảng thời gian thực giữa hai mẫu: một logical core bận toàn kỳ là 100% trên thang `cpu_one_logical_pct`; `cpu_machine_pct` chia thêm số logical processor từ mọi nhóm Windows. Mẫu đầu không có phần trăm CPU.
- `AGGREGATE` gồm count/total/mean/max theo microsecond và tổng volume cho GUI, drain, texture và Wasmtime. Histogram GUI có cận trên 2/4/8/16/32/64/128 ms và một bucket lớn hơn 128 ms. P50 và P95 cần ít nhất 20 giá trị. P99 cần ít nhất 100. Giá trị là cận trên bucket chứa nearest rank. Nếu percentile nằm trong bucket mở hoặc mẫu thiếu, giá trị là `null`. Bộ đếm atomic có thể qua ranh giới kỳ đo theo thứ tự khác nhau. Dùng histogram và số đếm để đối chiếu.
- `AGGREGATE.data.sidebar_search_ms` (RC.10) là **bốn số đếm** lượt tính lại kết quả tin nhắn trong thanh bên, theo thời lượng <8, 8 đến <16, 16 đến <100 và ≥100 ms. Ví dụ `[5,2,1,0]` là 8 lượt tính, một lượt mất từ 16 đến dưới 100 ms. Đo từ lúc bắt đầu quét tin trong RAM tới khi đã thử ghép kết quả SQLite nếu cần, kể cả mở kho, lỗi hoặc thoát sớm khi panic được bắt. Không bao gồm lọc và sắp xếp hội thoại, chờ thao tác, hiển thị kết quả hay điều hướng đến tin. **Không phải** số lần người dùng tìm kiếm: khi đang tìm, cùng một truy vấn có thể tính lại trên nhiều lần vẽ. Mốc 8/16 ms chỉ để phân loại, không đo tần số quét; ≥100 ms là dấu hiệu cần điều tra, không khẳng định người dùng thấy chậm.
- Chỉ đo khi logger hoạt động và nhánh tính kết quả tin thực sự chạy (truy vấn đủ dài, không khớp mã ẩn hội thoại). Không lưu phím, nội dung hay độ dài truy vấn, mã ẩn, số kết quả, định danh hoặc thời điểm từng lượt. Bốn bộ đếm nguyên tử dùng chung trong tiến trình, ghi theo kỳ hiện có và khi kết thúc bình thường. Khi tắt từ đầu phiên, không đọc đồng hồ ở hook. Thiếu trường không có nghĩa là không có lần chậm; bốn số 0 chỉ có nghĩa là chưa thu mẫu trong kỳ. Không đo riêng SQL, không suy ra độ trễ từ phím bấm đến pixel.
- `AGGREGATE.data.image_stages` gồm các số đếm khác 0 của `avatar` và `thumbnail`. Các bước gồm `requested`, `cache_hit`, `network`, `denied` (401/403), `missing` (404/410), `limited` (429), `other_http`, `timeout`, `transport`, `body_error`, `decode_error`, `cache_write_error`, `decoded`, `queue_eviction` và `uploaded`. Đếm lượt qua từng bước, gồm lần thử lại. `cache_hit` gồm cả avatar trong cache cũ. `queue_eviction` tính theo ảnh bị loại, kể cả avatar mới đến khi cả hàng đợi đã dành cho nội dung khác. Một lượt có thể qua nhiều kỳ ghi. Không ghi khóa, URL, đường dẫn, nội dung hay thông báo lỗi. Không tính ảnh từ kho sao lưu. Bắt đầu đưa ảnh vào bộ nhớ đồ họa chưa xác nhận ảnh hiện trên màn hình.
- `ANOMALY` là tín hiệu điều tra, có cooldown 300 giây giữa các bản ghi. Ngưỡng hiện tại là ít nhất tám lần GUI đạt budget giữa hai mẫu CPU tiến trình ≥5% toàn máy qua hai mẫu idle, hoặc Private Bytes tăng ít nhất 8 MiB trong ba khoảng idle liên tiếp cùng profile và nguồn điện. Không thay đổi chính sách hiệu năng.
- `PANIC_OBSERVED` là hook Rust đã quan sát một panic. Panic có thể được bắt và ứng dụng tiếp tục. Từ RC.7, `CRASH_DETECTED` dành cho panic thoát khỏi ranh giới gọi GUI và được truyền tiếp để tiến trình kết thúc theo cơ chế chuẩn. `GUI_EXIT_ERROR` ghi khi lời gọi GUI trả lỗi. `ABNORMAL_TERMINATION` cho biết log phiên trước thiếu bản ghi kết thúc hoặc dấu hiệu đạt giới hạn. Sự kiện này không quy nguyên nhân. Bản ghi cuối do logger tạo theo cơ chế best effort. Mất điện, kill hoặc lỗi ổ đĩa có thể mất cả batch.

Hai mốc GUI có phạm vi riêng. `FIRST_WINDOW_VISIBLE` đánh dấu callback GUI đầu tiên làm mốc gần đúng. `APPLICATION_READY` đánh dấu callback chính đầu tiên không bị bỏ. Đây là thời điểm phần UI hoàn tất, không xác minh đã đăng nhập, hoàn tất đồng bộ hoặc Windows compositor đã trình bày khung hình.

## Chẩn đoán đồng bộ điện thoại từ mã phát triển RC.10

Đọc các sự kiện trong cùng phiên. Nếu chỉ có `server_refresh`, chưa có bằng chứng ứng dụng bắt đầu gửi yêu cầu tới điện thoại. Các sự kiện dưới đây chỉ ghi tên bước. Không gửi tệp phiên, khóa, mã QR hoặc nội dung hội thoại khi báo lỗi.

| Sự kiện | Điều quan sát được |
| --- | --- |
| `SYNC_QUEUED` | Yêu cầu thủ công đang chờ lượt cập nhật trước kết thúc. |
| `SYNC_REQUESTED` | Bắt đầu xử lý yêu cầu thủ công. Chưa xác nhận điện thoại đã nhận yêu cầu. |
| `SYNC_V2_INIT_FAILED` | Không khởi tạo được phiên V2. |
| `SYNC_V2_DISPATCH_FAILED` | Đã khởi tạo nhưng không gửi thành công yêu cầu V2. |
| `SYNC_V2_NO_RESPONSE` | Không ghi nhận trạng thái trong khoảng thăm dò V2. |
| `SYNC_FALLBACK` | Không khởi tạo được V2 hoặc hết cửa sổ thăm dò mà chưa có phản hồi khớp. Chuyển sang thử V1. |
| `SYNC_CURSOR_HELD` | Trang điều khiển hỏng, mơ hồ hoặc chưa có nơi xử lý. Không dùng mốc mới. |
| `SYNC_HISTORICAL_CONTROLS_SKIPPED` | Lượt lp_control ban đầu có sự kiện lịch sử. Không dùng lại để xác nhận hoặc nhập gói. |
| `SYNC_REQUEST_STOPPED` | GET khởi tạo không có kết quả thành công rõ ràng. Dừng đường gửi đó. |
| `SYNC_CORRELATION_MISSING` | Thiếu mã, mã không nhất quán hoặc phản hồi không đủ để xác nhận. |
| `SYNC_MAPPING_CONFLICT` | Không xác định được hội thoại an toàn hoặc loại hội thoại xung đột. |
| `SYNC_V2_STALE_CONTROL` | Phản hồi không thuộc lượt V2 đang nhận. |
| `SYNC_V2_QUEUE_FULL` | Đã có 512 lô đang chờ. Không thay lô cũ bằng lô mới. |
| `SYNC_V2_TRACKING_FULL` | Đã giữ 2.048 dấu lô khác nhau trong lượt. Dừng nhận lô mới. |
| `SYNC_V2_BATCH_FAILED` | Dữ liệu đầu vào không hợp lệ hoặc worker không hoàn thành lô. |
| `SYNC_V2_TRANSFER_ERROR` | Nhận lỗi V2 khớp lượt. Kể cả lỗi chưa ở lô cuối cũng ngăn kết quả thành công. |
| `SYNC_V2_METADATA_RETRY` | Có lô tin chờ metadata đủ 12 giây. Đóng lượt cũ, thử lại một lần khi chưa có lỗi hay tin mới. |
| `SYNC_V2_PARTIAL` | Lượt không đầy đủ sau khi đã ghi tin mới. |
| `SYNC_V2_FAILED` | Lượt thất bại khi chưa ghi tin mới. |
| `SYNC_V2_CANCELLED` | Dừng hoặc từ chối yêu cầu V2. |
| `SYNC_V1_REQUEST_FAILED` | Không chuẩn bị được yêu cầu V1 hoặc không nhận được phản hồi chấp nhận. |
| `SYNC_V1_ACCEPTED` | Máy chủ chấp nhận yêu cầu V1. Chưa biết điện thoại có hiện hộp thoại hay không. |
| `SYNC_V1_PREPARATION_WAIT` | Nhận tín hiệu dương không có mã lượt khi đang chờ V1. Chỉ dành thêm thời gian nhận gói, chưa coi là xác nhận. |
| `SYNC_V1_PREPARATION_TIMEOUT` | Sau tín hiệu trên, vẫn chưa nhận được thông báo có gói trong khoảng chờ. |
| `SYNC_V1_PACKAGE_UNSCOPED` | Thông báo gói đến khi không có lượt V1. Ứng dụng bỏ qua, không tải và không lưu dấu gói. |
| `SYNC_V1_PACKAGE_RECEIVED` | Nhận thông báo có gói V1 để tải. Chưa xác nhận đã tải hoặc đọc được gói. |
| `SYNC_V1_DOWNLOAD_FAILED` | Không lấy được phản hồi thành công, không đọc được dữ liệu tải về hoặc gói quá ngắn. |
| `SYNC_V1_DOWNLOAD_TIMEOUT` | Hết thời gian gửi yêu cầu hoặc đọc dữ liệu. |
| `SYNC_V1_DOWNLOAD_TRANSPORT` | Lỗi gửi yêu cầu trước khi nhận phản hồi. |
| `SYNC_V1_DOWNLOAD_DENIED` | Máy chủ trả HTTP 401 hoặc 403. Dừng thử. |
| `SYNC_V1_DOWNLOAD_LIMITED` | Máy chủ trả HTTP 429. Chờ dịch vụ cho phép. |
| `SYNC_V1_DOWNLOAD_MISSING` | Máy chủ trả HTTP 404 hoặc 410. |
| `SYNC_V1_DOWNLOAD_HTTP` | Trạng thái HTTP khác ngoài nhóm thành công. |
| `SYNC_V1_DOWNLOAD_BODY` | Không đọc được hết dữ liệu trả về. |
| `SYNC_V1_DOWNLOAD_SHORT` | Đã đọc xong nhưng dữ liệu ngắn hơn ngưỡng 48 byte. |
| `SYNC_V1_DECRYPT_FAILED` | Không có khóa phù hợp, không đọc được khóa hoặc thao tác giải mã thất bại. |
| `SYNC_V1_DIRECTORY_FAILED` | Không đọc được phần đầu hoặc danh mục sau khi giải mã. Chưa đủ căn cứ kết luận định dạng Android đã thay đổi. |
| `SYNC_V1_DECOMPRESS_FAILED` | Thiếu luồng XZ, giải nén thất bại hoặc độ dài không khớp danh mục. |
| `SYNC_V1_STAGING_FAILED` | Không tạo được thư mục hoặc tệp tạm. |
| `SYNC_V1_MAPPING_FAILED` | Yêu cầu ghép mã thất bại hoặc còn tệp chưa ghép được với hội thoại. |
| `SYNC_V1_CONVERSATION_FAILED` | Không đọc được hội thoại hoặc có dòng dữ liệu không hợp lệ. |
| `SYNC_V1_STORAGE_FAILED` | Không mở, ghi hoặc nạp lại được cơ sở dữ liệu đích. |
| `SYNC_V1_PACKAGE_FAILED` | Có lỗi tải, giải mã, đọc hoặc nhập gói V1. Một phần dữ liệu có thể đã được lưu. |
| `SYNC_V1_ERROR_MINUS_ONE` | Nhận lỗi chuyển dữ liệu V1 mã `-1` khớp với yêu cầu đang chạy. Ghi một lần cho lỗi kết thúc lượt. Chưa xác định nguyên nhân. |
| `SYNC_V1_TRANSFER_FAILED` | Nhận mã lỗi chuyển dữ liệu V1 khác. |
| `SYNC_CONFIRMATION_TIMEOUT` | Hết thời gian chờ xác nhận. |
| `SYNC_PHONE_IMPORTED` | Bước nhận dữ liệu điện thoại báo hoàn tất, có thể có 0 tin mới. |

Các sự kiện RC.10 chỉ ghi mã cố định. Không thêm mã tài khoản, hội thoại, con trỏ, syncId, session_id của giao thức, URL, dấu băm, khóa hoặc thông báo thô. Một trang có thể được kiểm tra nhiều lần. Không dùng số bản ghi lỗi để đếm lượt. Lượt V2 chỉ ghi `SYNC_PHONE_IMPORTED` sau khi nhận mốc cuối hợp lệ và ổn định, đã xử lý hết hàng đợi và không có lỗi. Giao diện đếm riêng hội thoại có tin trong SQLite và hội thoại đang có tin trong bộ nhớ.

Khi nhập gói thất bại, ứng dụng ghi mã bước rồi ghi `SYNC_V1_PACKAGE_FAILED` cho cùng một lỗi. Nếu vừa có tệp chưa ghép vừa có mục không đọc được, mã bước ưu tiên lỗi ghép. Số tin đã lưu trước lỗi có thể xuất hiện trong giao diện. Nhật ký bước không chứa URL, tên tệp, định danh, khóa, nội dung tin hay chuỗi lỗi từ thư viện.

Khi thử trên Android với tài khoản thử nghiệm, giữ Zalo đang mở, yêu cầu đồng bộ một lần và ghi nhận riêng việc hộp thoại có xuất hiện hay không. Nếu có xác nhận, kiểm tra tin nhắn mẫu trong hội thoại cá nhân sau khi mở lại. Việc tải được Nhóm và Cloud không xác nhận đồng bộ từ điện thoại.

## Nguồn và giới hạn

| Chỉ số | Nguồn và phạm vi |
| --- | --- |
| Windows build, display và CPU | RtlGetVersion, EnumDisplaySettingsW của màn hình chính và chuỗi CPUID x64. Không có khóa Registry hay thông tin thiết bị định danh. |
| Pin/RAM | GetSystemPowerStatus, GlobalMemoryStatusEx và số logical processor có sẵn cho tiến trình. Chỉ số phần trăm model pressure là memory load hệ thống. |
| Private Bytes / Working Set / page faults | PSAPI PROCESS_MEMORY_COUNTERS_EX2, fallback EX. Số liệu theo byte, gồm Working Set peak từ lúc mở tiến trình và số lỗi trang cộng dồn. Working Set có thể chứa trang chia sẻ. Page faults gồm loại mềm và cứng. Private Working Set có mặt khi EX2 ghi trường PrivateWorkingSetSize. K32GetPerformanceInfo cho tổng commit và commit limit của hệ thống. |
| CPU / handles / I/O | GetProcessTimes (100 ns), GetProcessHandleCount, GetProcessIoCounters. Read/write transfer counts và operations cộng dồn theo process, có thể gồm thiết bị hoặc I/O ngoài ổ đĩa. |
| GUI | Wall time của callback, drain UI và gọi upload texture. GUI count là số callback. Texture cache ghi số mục, ngân sách, RGBA byte ước tính và eviction trong kỳ. Queue budget hits là proxy backlog, chưa có depth. Byte texture là ước tính RGBA ở lớp ứng dụng. |
| Codec | `codec_supervisors` đếm supervisor streaming. Từ RC.9 có thêm số child media do ứng dụng trực tiếp quản lý và kết quả dọn dẹp, mô tả bên dưới. |
| Unavailable | Chưa đo GPU cụ thể dùng để render, driver, VRAM/engine, codec capabilities, storage type, P/E/LP, I/O disk riêng, hard fault theo loại, wakeups, context switch, CPU/RAM tiến trình con hoặc điện năng. Dùng Developer TestKit khi có nguồn đo riêng. |

### Mất bằng chứng và phạm vi chẩn đoán

- Ghi cục bộ vào cùng một tệp. Phiên Lite chỉ bắt đầu ghi khi có khóa hồ sơ và không bị tắt bởi cờ, biến môi trường hoặc tùy chọn. Tắt không ghi cả hàng “đã tắt”. **Không có tệp không đủ để suy ra người dùng tắt**. Cài đặt phân biệt không bật, không khởi tạo hoặc không duy trì được writer, đang bật, lỗi đầu ra ở lô gần nhất, chạm giới hạn và dừng. Trạng thái cập nhật theo lô chứ không kiểm tra ổ đĩa trên GUI.
- Tổng sức chứa chờ 256, gồm 240 chỗ chính và 16 dự phòng cho sự kiện ưu tiên khi khóa chính bận hoặc không có chỗ phù hợp. Mỗi lượt chỉ thử khóa từng vùng tối đa một lần. Trong một vùng đầy, hàng quan trọng hơn được thay hàng ưu tiên thấp nhất: sự kiện critical như panic, tiếp đến span lỗi và một số finding lỗi/xung đột, rồi evidence khác, cuối cùng sự kiện thường. Khi cả hai không nhận được vẫn mất bằng chứng. Writer duy nhất tách tối đa 256 hàng thành một lô trước I/O. Ghi sớm khi có critical hoặc vùng dự phòng, gom khoảng 5 giây cho hàng thường. Mẫu đầu, khoảng 60 giây hoạt động, 300 giây idle và lần thoát vẫn theo đồng hồ cũ. Không có timer hay tiến trình mới.
- **attempt_seq** trong data là thứ tự thử vào hàng đợi trong phiên (từ 1), không phải ID tin hay thứ tự ghi đĩa. Luồng đồng thời có thể đảo thứ tự; một khoảng trống chưa đủ để quy nguyên nhân. Hàng do writer tạo không có số này. **AGGREGATE.dropped_records** vẫn tính số bị từ chối cộng số bị thay trong kỳ, không tính lỗi I/O. **AGGREGATE.data.admission** và **SESSION_SUMMARY.data.admission** là bộ đếm cộng dồn trong phiên: attempts, admitted, via_reserve (tập con của admitted), rejected_busy, rejected_full, rejected_closed (lý do lần thử cuối), displaced (đã nhận nhưng bị thay). Khi không còn producer đang gửi, attempts = admitted + ba lý do từ chối; queue_drained = admitted − displaced sau tháo hết. Các bộ đếm atomic đọc rời có thể tạm lệch nhau. Không đếm thao tác không qua hook hoặc khi logging bị tắt.
- **storage** đếm yêu cầu ghi của writer, gồm cả mẫu và tổng hợp, không đếm riêng header, marker hoặc dấu tách dòng. failed_writes là lượt mở/ghi báo lỗi, flush_errors là lượt flush lỗi, unconfirmed_batch_rows là số hàng trước đó trong lô lỗi **có thể** mất, chưa chắc mất hết. flushed_rows đếm hàng đã qua flush không báo lỗi, không bảo đảm fsync. capped_rows là hàng bị ngừng do hạn mức, tail_errors là lỗi đọc đuôi khi kiểm tra phiên trước, torn_separated là lần tách dòng cuối bị rách. Không phát lại lô lỗi. Bộ đếm phục hồi trong cùng tiến trình nếu đầu ra ghi được lại. LOG_LIMIT_REACHED báo thiếu phần sau nếu còn đủ chỗ; không nối marker lặp khi lần mở đầu lỗi rồi tệp cũ truy cập lại được. Xóa tệp sau khi tự sao lưu để ghi tiếp.
- **SESSION_SUMMARY** là ảnh chụp trước hàng kết thúc, sau lần flush lô dữ liệu. Đọc cùng build_commit, source_state, coverage=partial, missing, queue_drained, evidence_drained, failed_spans_by_subsystem, performance_anomalies và shutdown_wait_expired_at_snapshot. Số span lỗi và anomaly đã quan sát không phải số lỗi sản phẩm hay xác nhận các hàng tương ứng đã xuống đĩa. terminal chỉ là kết quả **dự kiến**: cần thấy hàng kết thúc thực tế. Chờ tối đa 500 ms khi thoát. Timeout có thể đến sau ảnh chụp; nguồn điện, kill, lỗi lưu trữ, giới hạn và thoát không hoàn tất có thể mất cả tổng hợp lẫn hàng cuối. Hàng tổng hợp không tự xác nhận lần ghi của chính nó. Không có bằng chứng nào xác nhận phủ toàn bộ.

Header lấy dữ liệu kỹ thuật từ build và API hệ thống. Runtime records chỉ nhận enum, số và cờ. Không đưa thông tin chat, đăng nhập, tên hoặc đường dẫn riêng, clipboard, payload, raw error, dump, hoặc dữ liệu cuộc gọi. Không có truyền dữ liệu. [Ánh xạ mã nguồn](OBSERVABILITY_MAP.md)

## Mạng nền từ RC.8

`NETWORK_AUTHENTICATION_REFUSED`, `NETWORK_ACCESS_REFUSED` và `NETWORK_BACKOFF_REQUESTED` ghi quyết định cố định cho phiên nội bộ. Không ghi URL, header, mã người dùng, nội dung từ máy chủ hoặc credential. `ws_outbound_queued` là số chỗ dùng tức thời của kênh gửi socket active (tối đa 32). Trường này là `null` khi socket chưa được xác thực hoặc nguồn mẫu đang bận. Nó không đại diện hàng đợi GUI hay các hàng đợi nhận.

`sqlite_begin_immediate` ghi thời gian của lệnh lấy quyền ghi SQLite, gồm chi phí câu lệnh và thời gian SQLite chờ nếu có tranh chấp. Đây không phải phép tách khoảng lock wait thuần. Span có kết quả và parent nếu có, không ghi SQL hay đường dẫn database.

## Mở rộng schema 1 từ RC.9 trên Windows

Các trường dưới đây là tùy chọn. Reader chấp nhận bản ghi cũ thiếu trường. Không có timer, tệp hay queue mới.

- `STARTUP_BEGIN.data.environment.platform.primary_adapter_vendor` dùng EnumDisplayDevicesW với tối đa 16 adapter và so khớp tiền tố cố định. Kết quả chỉ có `intel`, `amd`, `nvidia` hoặc null. Không ghi DeviceID, tên thiết bị hay chuỗi driver. Adapter của màn hình chính có thể khác GPU thực thi.
- `FIRST_WINDOW_VISIBLE.data.window` lấy `native_scale_percent` từ viewport egui ở callback đầu, làm tròn theo phần trăm trước mức zoom của app. `backend` lấy từ context hiện hữu, chỉ có `glow_opengl`, `glow_gles` hoặc null. `gl_version` là hai số major, minor hoặc null. Không truy vấn GL mỗi frame.
- `RESOURCE_SAMPLE.data.counters.thread_count` lấy số thread của tiến trình hiện tại qua PssCaptureSnapshot với PSS_CAPTURE_THREADS và PssQuerySnapshot. Chỉ lấy số lượng, không lấy thread context hoặc memory clone. Writer giải phóng snapshot sau truy vấn và ghi null nếu thiếu nguồn.
- `RESOURCE_SAMPLE.data.owned_media_children` đếm chỗ giữ từ ngay trước spawn đến khi chủ sở hữu đã xác nhận exit và nhả child. Có thể bao gồm spawn đang thực hiện hoặc chờ đóng pipe. Các bộ đếm `media_children_started`, `media_children_reaped`, `media_children_cancelled`, `media_children_timed_out` lần lượt đếm spawn thành công, đã xác nhận thoát, yêu cầu dừng do kết thúc hoặc hủy streaming và hết hạn. Tích lũy trong tiến trình, không reset theo mẫu. Các lần đọc atomic có thể lệch nhau tại biên. Không xuất PID, lệnh, thiết bị hoặc nội dung. Phạm vi gồm streaming, dò phiên bản, DirectShow và chuyển mã ảnh/thumbnail của app. Không gồm tiến trình TestKit hay cháu của FFmpeg.
- `media_cleanup.items` của RC.9 là số chỗ media còn giữ sau khoảng chờ tối đa 600 ms sau GUI. RC.8 chỉ đếm supervisor. Phải so theo phiên bản. Khi không xác nhận được việc thu hồi, số còn giữ có thể cao hơn số tiến trình thực sự chạy.

## Tính đúng của dữ liệu nhóm

`GROUP_ROSTER` dùng subsystem `group`. Mỗi kết quả tải hoặc làm mới sinh tối đa một hàng. `id` là số thao tác cục bộ trong phiên. Không ghi ticket tài khoản. `reported` là totalMember của lần này, `returned` là số ID hợp lệ khác nhau trong phản hồi, `prior` là tổng đã biết trước khi áp dụng. `total`, `loaded`, `displayed` là tổng sau hợp nhất, số ID giữ tại máy và tổng dùng chung cho hai nhãn GUI. Giá trị null nghĩa là chưa biết. Số 0 là giá trị có thật. Đây là kiểm tra mô hình hiển thị, không đo pixel.

Khi có phản hồi đã phân tích, `input.list_entries`, `input.map_entries`, `input.sample_entries` là độ dài memVerList, memberVerMap, topMember trước chuẩn hóa. Null nếu không có đúng kiểu. `input.used_map_fallback` được giữ để đọc log cũ. Sau `f651a0b` với bản sửa quyền xem, trường này luôn false. Không suy quyền từ số lượng. Không ghi khóa hay phần tử. Không cộng các số này để suy ra số người.

`coverage` có unknown, partial, complete, conflicting. `fetch` tách riêng kết quả tải, kể cả thiếu hồ sơ khi đã đủ ID. `finding` là consistent, partial, unknown, failed hoặc stale. Chỉ `count_mismatch` (nhãn hoặc tổng bị thay sai so với reported hay prior) và `loaded_exceeds_total` (nhiều ID hơn tổng trong cùng phản hồi) xác nhận mâu thuẫn. Số liệu từ hai thời điểm khác nhau không chứng minh lỗi phía máy chủ. Kết quả bị loại trước khi đọc nhóm chỉ có id và finding. Không có dòng không có nghĩa là thành công.

## Kiểm tra tại điểm thay đổi trạng thái

`FUNCTIONAL_CHECK` thuộc subsystem `correctness`. Đây là phần mở rộng tương thích của Schema 1. Giữ nguyên một tệp tự động, giới hạn mặc định 64 MiB, tối đa 256 mục chờ và một writer. Producer gửi enum và số qua try_lock. Writer chuyển thành JSON. Không lấy mẫu nội dung, không mở thêm kết nối, không truy vấn lại SQLite để kiểm tra. Khi nghẽn, bản ghi có thể bị bỏ. Xem chỉ số rơi hàng và LOG_LIMIT_REACHED trước khi diễn giải khoảng trống.

Đọc `data.check`, `data.finding`, `data.id` và `data.elapsed_session_us` trong phạm vi `build_commit` và `session_id`. id do chương trình sinh, không phải mã giao thức. Dùng cùng id với span cha khi có thể. Riêng snapshot_write dùng id của thread_cache_write và theo trường parent về thao tác đồng bộ. Những kiểm tra độc lập có id riêng. Không ghép các dòng chỉ vì chúng gần nhau về thời gian. Các trường số sau đây chỉ xuất hiện đúng loại. Null là thiếu phép đo.

| check | Số liệu và cách đọc |
| --- | --- |
| mobile_write | attempted đếm số dòng đã đi qua vòng lặp. inserted chỉ có sau COMMIT. reused nghĩa là có dòng cũ hoặc cập nhật, không chứng minh chèn trùng. failed có thể xảy ra cả trước vòng lặp. Chỉ số chèn lớn hơn số đã xử lý mới là count_mismatch. |
| snapshot_persist, snapshot_hydrate, snapshot_write | inserted của snapshot_persist là số tin được chèn trong giao dịch snapshot. Xem riêng lỗi nạp lại và lỗi ghi JSON. Lỗi cache không phủ nhận COMMIT trước đó. |
| sync_result | added là tổng số tin mới được báo cáo, imported chỉ có khi bước nhập điện thoại báo thành công. imported lớn hơn added là count_mismatch. partial có thể đi cùng tin đã lưu, failed không chứng minh SQLite rỗng. cancelled không dùng số 0 mặc định làm bằng chứng. |
| sync_coverage | persisted đếm hội thoại SQLite có tin. loaded đếm hội thoại có tin trong bộ nhớ GUI. Ít hơn là partial. Nhiều hơn hoặc thiếu nguồn là unknown. consistent chỉ xác nhận bằng nhau về số lượng. |
| v2_completion | pending, in_flight và missing_metadata đi kèm incomplete khi kết quả Complete mâu thuẫn với trạng thái công việc. |
| local_history_callback | exact cho biết yêu cầu định vị một tin cụ thể, không xác nhận đã tìm thấy. stale là yêu cầu không còn hiện hành, rejected là đích đã khóa, conflict là trang không cùng hội thoại hoặc loại, failed là thao tác không trả trang. |
| Các check còn lại | Không ghi thêm số liệu. Tra vị trí và điều kiện phát tại OBSERVABILITY_MAP.md. |

Phân loại sự cố theo mức bằng chứng. conflict, out_of_order, count_mismatch và incomplete chỉ xác nhận mâu thuẫn tại ranh giới đã ghi. ambiguous cho biết không thể phân biệt danh tính tin một cách an toàn. rejected cho biết trạng thái hiện tại không cho phép áp dụng thao tác (ví dụ đích đã khóa hoặc nội dung đã ẩn). unknown, partial, stale, reused và cancelled không tự chứng minh mất dữ liệu. failed cho biết thao tác thất bại. Với V1 đọc riêng giai đoạn chờ, lỗi tải, SYNC_PHONE_IMPORTED, snapshot_persist, thread_cache_write và sync_coverage. Không suy ra đã lưu bền sau khởi động lại từ một lần nhập.

### Đo chi phí cục bộ

Chạy riêng `cargo test --locked --no-default-features --features lite --test rc10_correctness_log -- --ignored --nocapture --test-threads=1` trong môi trường thử. Chạy lại executable để mỗi lượt có singleton mới. Bài đo dùng cùng 128 lần gửi GROUP_ROSTER trước và sau start, đo riêng finish và đếm hàng thực ghi. Trên Linux debug, 7 lượt đều ghi 128/128. Trung vị producer tắt 8.103 ns, bật 34.430 ns trên 128 lần, chênh khoảng 206 ns mỗi lần. Trung vị đóng và xả 4.979 microsecond. Tệp cả header và vòng đời dài 53.895–54.023 byte. Phép đo nhỏ này không đại diện cho render, tải kéo dài, ổ đĩa Windows hay độ trễ mạng.

## Đọc cùng số liệu của Developer TestKit

Không có bộ lấy mẫu mới trong Nhevio. `RESOURCE_SAMPLE` là số liệu tiến trình ứng dụng. `idle` gồm cả mất focus, thu nhỏ hoặc vào khay, không thay cho phân pha của TestKit. Trong `BENCHMARK.json` khi `cpu_requires_matched_endpoints=true`, số liệu CPU lấy mẫu chỉ tính khoảng dương cùng client, pha và lượt, khớp đủ tiến trình quan sát ở cả hai đầu. `cpu_machine.observed_ms` là thời gian đã tính, `phases[].excluded_cpu_ms` là tổng độ dài các khoảng bị loại, `no_cpu_interval_samples` đếm mẫu không có khoảng dương. Không có khoảng hợp lệ thì CPU là null, không phải 0. `attributed_cpu_intervals` vẫn đếm cả khoảng chỉ có một phần dữ liệu. `METRICS.csv` giữ mẫu thô. Đối chiếu từng pha trước khi so sánh: khoảng có thay đổi tiến trình có thể chính là lúc tải cao. Không suy rộng sang toàn bộ phiên hoặc tiến trình sống giữa hai mẫu.

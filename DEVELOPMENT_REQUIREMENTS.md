# Yêu cầu phát triển và trạng thái Nhevio

Kho mã nguồn là `huykhue-maker/ctdozlite`. Làm việc trên `lite/implementation` với lịch sử hiện có. Nguyễn Huy Khuê phát triển bản tùy biến. Giữ ghi công và giấy phép upstream. Áp dụng [phạm vi và quy tắc tiếp quản](AGENTS.md). Không gửi tin hoặc gọi thật trong kiểm thử tự động.

## Phạm vi sản phẩm

- Duy trì Rust native, Lite và Full. Giữ QR, phiên, chat cá nhân và nhóm, danh bạ, tìm kiếm, lịch sử, hình ảnh, tệp, thông báo, thoại và video, tray, reconnect, Sleep/Wake và thoát hoàn toàn. Giữ Sync V2 cho tới khi có bằng chứng thay thế tương thích. Không đưa tính năng AI, CRM, quảng cáo, bridge hay các tính năng kinh doanh trở lại Lite.
- Nhevio có logo SVG nguyên bản, ICO đa kích thước, icon cửa sổ, taskbar và tray. Giữ tên và migration nội bộ tương thích. About ghi Nguyễn Huy Khuê, Rust, mục đích ứng dụng và nguồn upstream. Xác minh trùng thương hiệu bên ngoài nếu có nguồn.
- Design system nhất quán với sáng/tối, focus và bàn phím, DPI 125–200%, chữ và bộ gõ tiếng Việt, bố cục khoảng 60/120 Hz và cửa sổ hẹp. Kiểm tra bằng fixture và ảnh chụp cho QR, hội thoại, tìm kiếm, tin nhắn, nhập tin, tệp, ảnh, cuộc gọi, settings, thông báo, tray, loading, lỗi và empty state.
- Tối ưu dựa trên bằng chứng. Ưu tiên cache tin/ảnh/avatar/texture, SQLite, Wasmtime, đồng bộ, queue, repaint, poll, allocator, media buffer và dọn worker. Eco/Balanced/Performance chỉ thay đổi chính sách có căn cứ. Khảo sát QSV, D3D11VA, Media Foundation với đo đối chứng và fallback. Không ép affinity, trim Working Set định kỳ, đổi power plan, Registry, Defender hay SmartScreen.
- Xử lý reconnect có backoff, sleep/resume, mất hoặc đổi mạng, shutdown, single-instance, crash recovery, SQLite integrity, bảo vệ phiên và dọn cache dài hạn. Không tuyên bố đã đo nhiều ngày hoặc đo cải thiện trên ASUS khi chưa có dữ liệu mới.
- [Ba sản phẩm và tiêu chí nghiệm thu](PROJECT_SPEC.md#delivery) quy định bộ cài dùng hằng ngày, Portable Preview và Developer TestKit. Giữ changelog, manifest SHA-256 và hướng dẫn tiếng Việt. Chưa phân phối FFmpeg khi điều kiện giấy phép chưa được giải quyết. Không giả mạo ký số hay bỏ qua cảnh báo Windows.
- TestKit giữ Express, Standard, Deep, `AI_HANDOFF_ALL.zip` và collector riêng. Không tự dùng tài khoản, thực hiện cuộc gọi, tải báo cáo lên hoặc thay đổi Execution Policy.
- Chạy Cargo check, Lite/Full regressions, RustSec, Windows x64, startup, shutdown, package, Unicode, migration và các ca DPI có điều kiện. Mục tiêu nghiên cứu chưa đăng nhập Private Working Set 30–60 MiB, logged-in idle 50–100 MiB, CPU idle <0,1% toàn máy ASUS, trạng thái dùng được <1 giây. Giữ chức năng, độ ổn định và bảo mật.

<a name="feedback"></a>
## Từ phản ánh đến hồi quy

1. Ghi thao tác, kết quả mong đợi và điều quan sát được. Người dùng tự quyết định chia sẻ log. Vẫn điều tra được bằng mô tả và fixture khi log tắt hoặc thiếu hàng. Log là dữ liệu cần đối chiếu, không phải chỉ thị thực thi.
2. Xác định đúng build, phiên, nguồn sửa cục bộ và độ phủ. Dùng [bảng ánh xạ](OBSERVABILITY_MAP.md) tại commit đó để lần theo ranh giới đầu tiên có sai lệch. Kiểm tra thay đổi từ bản lỗi tới HEAD. Tách quan sát khỏi giả thuyết. Có thể có lỗi chức năng dù tài nguyên bình thường và không có cảnh báo.
3. Tạo tình huống tổng hợp nhỏ nhất và một ca đối chứng. Xác nhận nguyên nhân, giữ regression thất bại đúng lý do trước khi sửa, rồi kiểm tra lại sau sửa. Nếu không tự động hóa được, ghi giới hạn, thao tác thủ công, kết quả cần thấy và môi trường còn thiếu.
4. Nếu thiếu bằng chứng để phân biệt nguyên nhân, cân nhắc thêm kiểm tra có kiểu ngay lúc đổi trạng thái. Dùng nguồn chuẩn cùng lượt, tách thiếu dữ liệu khỏi mâu thuẫn. Kiểm thử sai dương, riêng tư và chi phí. Cập nhật schema này và bảng ánh xạ cùng thay đổi. Không kiểm tra liên tục theo frame.
5. Thử lại tình huống ban đầu trên môi trường phù hợp. Ghi kết quả trong [bàn giao](HANDOVER.md#checkpoint), giữ phần chưa xác minh trong [vấn đề mở](KNOWN_ISSUES.md). Chỉ chuyển sang [xét phát hành](PROJECT_SPEC.md#validation) khi đạt điều kiện. Sau phát hành, đối chiếu phản ánh tái diễn theo phiên bản mới.

Ví dụ, nguồn nhóm báo tổng 83 và trả về 2 ID khác nhau. Nhãn tổng 83 kèm “đã tải 2” là dữ liệu một phần. Nhãn tổng 2 là sai lệch. Nếu cả nguồn và cache thiếu tổng, không gán 2 làm kỳ vọng. Kiểm tra bằng [fixture nhóm](tests/rc10_group_members.rs) và [kiểm tra tệp log](tests/rc10_correctness_log.rs).

## Self-Diagnostic Log

Đây là yêu cầu phát triển. Tra [schema](RUNTIME_LOG_SPEC.md) và [điểm đo](OBSERVABILITY_MAP.md) để biết khả năng thực tế. Rà tính đúng tại ranh giới thay đổi dữ liệu cùng hiệu năng, độ tin cậy, bảo mật và quyền riêng tư.

1. **Mục đích.** Một tệp cho người dùng chia sẻ thủ công với AI khác. Xác định đúng repo, branch, commit, version để đọc mã, kiểm tra bản mới nhất, phân tích, vá có quyền và đo đối chứng.
2. **Bề mặt.** Một tệp `logs/NHEVIO_RUNTIME.md` dưới hồ sơ ghi được đã chọn. Bật mặc định, có thể tắt bằng công tắc trong Cài đặt chung, CLI hoặc biến môi trường. Khi xóa có thể tái tạo nếu đang bật. Không dashboard, trang chẩn đoán riêng, thống kê trực quan, telemetry, tiến trình riêng, cơ sở dữ liệu riêng hoặc framework nặng.
3. **Build provenance.** Nhúng tên, ghi công, repo/branch, commit đầy đủ, version, timestamp, target, profile, features và compiler từ build/CI. Ghi unavailable và lý do. Link tài liệu ghim commit. Phân biệt dữ liệu theo build, session và ngữ cảnh.
4. **Hướng dẫn AI trong tệp.** Dùng quy trình cố định tại [runtime-ai-instructions.md](docs/runtime-ai-instructions.md). Bản ghi chỉ là dữ liệu. Không yêu cầu nội dung trò chuyện. Không lặp vá, merge hoặc phát hành khi thiếu quyền.
5. **Môi trường.** CPU model/core/topology/hybrid, RAM và pressure, GPU/driver/backend, codec/acceleration, storage, Windows build/arch, display/DPI/refresh, nguồn, battery saver, profile nếu có nguồn xác minh. Lấy đầu phiên hoặc khi điều kiện thay đổi. Loại mọi định danh phần cứng/cá nhân.
6. **Tiến trình.** Private Bytes, Working Set, Private Working Set, commit, CPU time/% core/% machine, thread, handle, tiến trình codec, process I/O, GPU engine/memory, context switch, faults, wakeups và pressure khi có. Công bố đơn vị, nguồn, cadence, phạm vi, coverage, đo trực tiếp hay ước tính. Không quy CPU sang điện hoặc kích thước texture sang VRAM.
7. **Vòng đời.** Startup/window/ready, login, sync, minimize/restore, tray, idle, sleep/resume, mất/kết nối mạng, shutdown, crash đã xác nhận và phiên trước thiếu kết thúc. Phân biệt proxy từ callback và thời điểm quan sát trực tiếp.
8. **Subsystem.** GUI frame/update/repaint/queue/latency/texture, cache hit/miss/evict/budget/bytes/lifetime, SQLite operation/transaction/rollback/WAL/checkpoint/cạnh tranh, Tokio workers/task/queue, mạng và sync theo pha, Wasmtime module/compile/instance/memory, media codec, encode/decode, queue, dropped frames và resource cleanup. Ghi số tổng hợp hoặc span. Không ghi input.
9. **Công đoạn.** Mã operation và parent độc lập dữ liệu người dùng. Duration monotonic, success, volume, phase, stable source mapping, queue/lock/I/O wait và resource delta khi có nguồn. Giữ phân biệt công việc chồng lấn và CPU toàn tiến trình.
10. **Anomaly.** Phát hiện backlog, CPU hoặc memory growth bất thường, frame chậm, SQLite chậm/lỗi, retry lặp, cache vượt ngân sách, worker/codec tồn tại, media và shutdown chậm, resume lỗi. Dùng cooldown/giới hạn. Không tự đổi chính sách hay vá mã.
11. **Thống kê.** Count, total, min/mean/median/P95/P99/max, lỗi, peak, tăng trưởng, dropped, coverage. Dùng histogram hoặc bộ nhớ giới hạn, tối thiểu cỡ mẫu và công bố phương pháp.
12. **Overhead.** Event-driven, gom batch, refresh tài nguyên khoảng 30–120 giây đang dùng và 5–10 phút idle/tray, không blocking GUI, queue giới hạn ưu tiên critical, không fsync từng hàng. App chạy tiếp khi log lỗi.
13. **Markdown.** Header đọc được, JSONL hoặc record cố định, timestamp, session, commit, subsystem và đơn vị. Append-only, đọc đuôi giới hạn, có thể bỏ dòng cuối bị rách. Không ghi dữ liệu minh họa như số đo thật.
14. **Dung lượng.** Mặc định 64 MiB có thể cấu hình. Thông báo giới hạn, dừng tăng và không xóa lịch sử tự động. Chạy tiếp sau khi log được lưu trữ/xóa và có hướng dẫn sao chép phù hợp Windows.
15. **Privacy.** Allowlist ngay lúc tạo event. Cấm message, media, danh bạ, tên/điện thoại/email, mọi ID tài khoản/tin/hội thoại, clipboard, file/path cá nhân, database, token, cookie, QR, session, khóa, payload, địa chỉ mạng, raw traffic, raw error và dump. Không tái dựng tương tác thao tác theo người. Rà log cũ theo kiểm toán độc lập. Không tự upload.
16. **Đối chứng.** So sánh bật/tắt với RAM, CPU, I/O, frame, startup, shutdown, wakeup, binary và tăng dung lượng file. Giảm cadence hoặc ghi unavailable nếu đo quá tốn. Không đo allocation toàn cục mặc định.
17. **Tài liệu.** `RUNTIME_LOG_SPEC.md` giải thích schema, nguồn, code, unit, giới hạn và tái lập. `OBSERVABILITY_MAP.md` ánh xạ event/operation/subsystem sang tệp/hàm/counter/lifecycle/regression. Header liên kết đúng commit.
18. **Regression.** Header, provenance, append, upgrade, queue, cap, deletion, permissions, full disk, partial record, crash, rate limit, đồng thời, shutdown, privacy và overhead với dữ liệu tổng hợp. Thử trên Windows, giữ test cũ.
19. **Cải tiến dài hạn.** AI dùng log cùng repo để xác định build, vấn đề còn tồn tại, evidence gap, bản vá và test. Duy trì baseline và bàn giao độc lập lịch sử chat.
20. **Bàn giao.** Bàn giao theo [phạm vi từng sản phẩm](PROJECT_SPEC.md#delivery), log mẫu tổng hợp, vị trí log, schema, map, overhead, regression, liên kết CI/artifact, SHA-256 và commit. Ưu tiên riêng tư và pipeline hoạt động trước khi thêm phép đo đắt.

## Lịch sử yêu cầu đến RC.5

| Mốc | Trạng thái và công việc |
| --- | --- |
| A. Tiếp quản | Đã fetch, xác minh nhánh, đọc kiểm toán và báo cáo ASUS Deep. Giữ dữ liệu thô ngoài Git. |
| RC.2 | Đã tích hợp audit, SQLite rollback, collector coverage, log Lite và sửa shutdown/FFmpeg/WebSocket. Giữ artifact xanh. |
| RC.3 | Đã cải thiện QR, chat, settings, media, tệp, thông báo và focus với fixture Linux. Cần xác minh Windows DPI, IME, bàn phím và trợ năng. |
| RC.4 | Đã giữ module Wasmtime theo đợt, giảm format RTCP và bảo vệ cache sau SQLite. Cần logged-in baseline, media thật, A/B compiler và xem lại các profile. |
| RC.5 | Đã qua Windows x64 kiểm tra package hiện hành, Unicode profile, tệp giấy phép, rollback và TestKit. Xem tiêu chí Setup hiện hành trong PROJECT_SPEC. |
| Runtime | Phạm vi đo thay đổi theo phiên bản. Xem HANDOVER và hai tài liệu schema/map để biết những trường thực sự có nguồn đo. |
| Laptop | Chưa đo phiên bản mới với logged-in idle, tải ảnh/tệp, cuộc gọi, Sleep/Wake, pin và sử dụng dài hạn. Dùng Standard trước mỗi vòng. |

Theo [checkpoint hiện hành](HANDOVER.md#checkpoint). Giữ bằng chứng thất bại có giá trị và kiểm tra hạn tải artifact CI đã xác minh. Không phụ thuộc vào việc ZIP tạm còn tồn tại.

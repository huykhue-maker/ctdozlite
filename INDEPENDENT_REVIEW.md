# Kiểm toán độc lập Nhevio

Ảnh chụp mã nguồn là `f2eb1b567060f5c3262f24cc24bc6af1172feab2` của `lite/implementation`. Kiểm toán chạy trên `review/independent`, bằng Linux Cloud và Rust 1.100.1. Mọi fixture đều tổng hợp. Các kết luận về màn hình Windows, thiết bị, giao thức dịch vụ và tài nguyên sau nhiều giờ cần kiểm tra riêng.

## Kết luận theo mức độ

| Mức | Vấn đề | Bằng chứng | Đề xuất |
| --- | --- | --- | --- |
| P1 | Snapshot SQLite để lại giao dịch mở nếu COMMIT lỗi | Regression thất bại trên snapshot gốc, đạt sau bản vá | Tích hợp rollback có điều kiện và giữ nguyên lỗi gốc |
| P2 | Peak RAM TestKit nhận mẫu thiếu tiến trình | Regression thất bại với 860 byte thay vì 120 byte, đạt sau bản vá | Áp cùng quy tắc độ phủ cho peak của pha và toàn lượt. Giữ mẫu thô |
| P1 cần xác minh | Tắt video có thể giữ luồng hoặc tiến trình codec lâu hơn phạm vi cuộc gọi | Kiểm tra mã, chưa có trace Windows | Cho supervisor giữ child handle, dùng deadline hủy và đợi đóng pipe |
| P1 cần xác minh | Sleep/Wake chưa chủ động kiểm tra lại socket chat | Nhánh báo thức hiện phục vụ khóa ứng dụng. Chưa đo mạng thực | Thêm test transport giả lập ngắt im lặng rồi quyết định watchdog |
| P1 cần xử lý | Log đồng bộ ghi metadata từ payload theo đường ghi thường trực | Kiểm tra mã. Chưa phân loại từng trường thực tế | Dùng danh sách trường trạng thái cho phép và thư mục dữ liệu ứng dụng |
| P2 cần xác minh | Snapshot cũ có thể ghi đè read-point mới nếu các tác vụ hoàn tất đảo thứ tự | Ghi từ nhiều tác vụ và upsert lấy giá trị khác rỗng | Test đóng/mở lại SQLite với snapshot tới muộn. Bảo toàn ý định đọc chủ động |
| P2 cần đo | GUI xử lý hàng đợi sự kiện tới khi rỗng | Có giới hạn upload texture, còn vòng xử lý sự kiện dùng hàng đợi không giới hạn | Đo độ sâu hàng đợi và thời gian mỗi frame. Giới hạn thời gian drain và gộp sự kiện thay thế được |
| P2 cần xác minh | Quit có thể thoát khi công việc ngoài writer cài đặt chưa xong | GUI chờ writer cài đặt, sau đó đường on_exit gọi process::exit | Handshake quiesce, flush và cleanup có deadline trước khi kết thúc |
| P3 | Tên chỉ số startup và điều kiện so sánh dễ bị hiểu quá rộng | TestKit kiểm tra hash và version trước khi đo cửa sổ đầu, đối chiếu điều kiện đã quan sát | Tách mở hồ sơ mới, mở lại và cold start hệ điều hành. So cùng phiên bản công cụ và workload |

Chưa có lỗi P0 được xác nhận trong lượt kiểm toán này.

## Hai regression và bản vá đề xuất

**SQLite.** Fixture in-memory cài ràng buộc kiểm tra ở COMMIT. Lượt lưu báo lỗi như mong đợi, nhưng `is_autocommit()` là false và giữ trạng thái snapshot chưa commit. Bản vá rollback cả lỗi statement lẫn lỗi COMMIT khi SQLite còn giao dịch. Test khẳng định không còn dữ liệu ghi dở, có thể ghi lại trên chính kết nối đó và lần ghi lặp không thêm bản trùng. [Mã gốc](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/store.rs#L3359) · [Bản vá và test](https://github.com/huykhue-maker/ctdozlite/commit/0fec916)

**TestKit.** Fixture gồm mẫu đủ hai tiến trình có Private Bytes 120 và mẫu thiếu một tiến trình có Private Bytes 860. Báo cáo cũ chọn 860 cho peak, trong khi thống kê độ dốc vốn lọc mẫu thiếu. Bản vá dùng cùng điều kiện cho peak tổng và peak từng pha, giữ mẫu chưa đủ trong CSV, dùng `null` khi thiếu mẫu đầy đủ và bỏ peak lịch sử từ báo cáo chưa khai báo quy tắc mới. [Mã gốc](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/tools/windows-testkit/src/report.rs#L293) · [Bản vá và test](https://github.com/huykhue-maker/ctdozlite/commit/338f549)

```bash
cargo test --locked --no-default-features --features lite --test independent_store_regressions
cargo test --locked --manifest-path tools/windows-testkit/Cargo.toml exported_memory_peaks_require_complete_process_samples
```

Sau bản vá, Linux đạt **366 test Lite, 426 test Full và 6 test TestKit**. Tám invariant đạt. Clippy nghiêm ngặt cho TestKit target `x86_64-pc-windows-msvc` đạt khi cross-check từ Linux. [Windows CI riêng của snapshot sản phẩm](https://github.com/huykhue-maker/ctdozlite/actions/runs/48814765687)

## Kiến trúc và rủi ro vận hành

- **Runtime.** GUI egui nhận sự kiện từ worker Tokio hai thread. Task nền xử lý HTTP, WebSocket, history và trạng thái gọi. Cần đo khi vừa sync, decode vừa cuộn. Giới hạn render/texture hiện có nên được giữ khi đo tải hỗn hợp. Với hàng đợi lệnh, đặt giới hạn theo từng loại để cảnh báo hoặc tạo backpressure, bảo toàn sự kiện tin nhắn bắt buộc. [GUI drain](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui.rs#L4679) · [Worker](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui/worker.rs#L1795)
- **Lịch sử và quyền sở hữu SQLite.** Sync V1/V2 hợp nhất và phân trang, SQLite WAL và snapshot nhanh phục vụ mở lại. Các tác vụ snapshot có thể đến từ nhiều đường. Nên đưa phần ghi trạng thái hội thoại qua một writer có generation theo phiên và kiểm tra thất bại trước khi xuất cache. Ca còn thiếu gồm snapshot chậm sau đổi tài khoản, COMMIT lỗi ở các đường bulk còn lại và phục hồi sau thiếu dung lượng. Test hiện tại mô phỏng lỗi COMMIT bằng ràng buộc hoãn, chưa mô phỏng lỗi I/O. [Lưu snapshot worker](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui/worker.rs#L3115) · [Upsert hội thoại](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/store.rs#L1904)
- **Reconnect.** Socket có backoff 2–30 giây và giữ cursor qua reconnect. Đường handshake chưa bọc deadline/cancel riêng, ping gửi định kỳ chưa kiểm chứng độ sống bằng inbound deadline, backoff là biến vòng ngoài và không reset theo phiên ổn định. Thêm connector loopback giả lập treo kết nối, ngắt im lặng và reconnect nhiều lần. Kiểm tra quyền sở hữu socket, outbox, tin trùng và cursor trước khi thay đổi nhịp giao thức. Ưu tiên đồng hồ giả cho deadline để tránh test phụ thuộc thời gian thực. [Vòng socket](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/socket.rs#L517) · [Xử lý báo thức](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui.rs#L7474)
- **Media và shutdown.** Preview đọc pipe FFmpeg đồng bộ và nhánh kill nằm sau lần đọc. Decoder nhận cũng ghi pipe đồng bộ trước khi tới cleanup. Đây là đường có thể bị chặn khi child không tiến triển, chưa xác nhận rò RAM hoặc deadlock trên máy thật. Reuse helper chạy pipe có deadline cho phần phù hợp, tách coordinator khỏi I/O chặn, dọn child rồi join worker. Fixture codec im lặng cần xác nhận số child, handle và thời gian thoát. Chốt tiêu chí shutdown theo cả hàng đợi cài đặt và tác vụ đang giữ tài nguyên. [Preview decoder](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/media.rs#L1787) · [Quit](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui.rs#L9693) · [on_exit](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/gui.rs#L7613)

## Bảo mật và quyền riêng tư

- **Session/TLS.** Windows dùng AES-256-GCM với khóa dữ liệu ngẫu nhiên bọc bằng DPAPI theo người dùng. Session lưu qua tệp tạm đã flush. JSON phiên cũ được nhận diện riêng để chuyển đổi. Reqwest và WebSocket dùng Rustls với kiểm chứng TLS theo cấu hình Cargo. Cần xác nhận hành vi Windows khi DPAPI thất bại, chuyển hồ sơ hoặc tệp legacy chỉ đọc. History SQLite, tệp tải xuống và RSA identity phục vụ đồng bộ có vòng đời riêng với session vault. Nên ghi rõ phạm vi bảo vệ và kiểm tra quyền thư mục theo từng hồ sơ. [Session vault](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/session_vault.rs#L60) · [Ghi tệp riêng](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/data_dir.rs#L421)
- **Diagnostics.** `--diagnostics` giới hạn kích thước và chọn trường cố định. Log đồng bộ cũ vẫn ghi theo đường riêng, có fallback thư mục tạm và có nơi chuyển phần payload vào nội dung log. Đề xuất chuẩn hóa theo event, khóa phạm vi ghi trong hồ sơ, kiểm tra redaction bằng dữ liệu tổng hợp và chỉ bật trace chi tiết ở môi trường phát triển. Việc tạo chuỗi debug trước khi kiểm tra cờ trace cũng là ứng viên giảm CPU. [Logger](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/logger.rs#L150) · [Log WebSocket](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/src/socket.rs#L755)
- **Supply chain.** RustSec `9af89d8dc6de67777f9d58b78106c8add835ea2b` ghi nhận 0 advisory dạng vulnerability trong mỗi lockfile. Run bỏ kiểm tra yanked. Cây Windows x64 normal/build có 335 cặp crate/phiên bản Lite và 75 cặp cho TestKit. Cảnh báo unmaintained hiện diện trong Lite gồm `audiopus_sys 0.2.2`, `chrono 0.4.45`, `ttf-parser 0.25.1`; TestKit có `chrono 0.4.46`. Hai cảnh báo unsound của `lru 0.12.5` thuộc graph ngoài Windows Lite đã kiểm tra. Giữ changelog cho ABI SQLite/Opus, Wasmtime/Cranelift và FFmpeg cài riêng. Advisory scan là một phần của kiểm chứng. [Cargo và feature](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/Cargo.toml#L15)
- **Artifact.** Workflow Windows kiểm tra PE, DLL, checksum và H.264 tổng hợp. Theo dõi chữ ký Authenticode và audit binary FFmpeg bên ngoài như hai đầu việc phân phối riêng. [Pipeline Windows](https://github.com/huykhue-maker/ctdozlite/blob/f2eb1b5/.github/workflows/windows-lite.yml)

## Dùng TestKit để quyết định tối ưu

1. Chạy ba lượt Standard cho mỗi bản trên cùng máy, nguồn điện, độ phân giải, hồ sơ và FFmpeg. Báo median/P95 từng pha, độ phủ process và overhead collector. Nêu tải nền có thể khác.
2. Ưu tiên số đo idle/tray và sau gọi. Chạy soak 8–24 giờ với nhiều vòng mở/đóng media, ghi Private Bytes, handles, thread count, độ trễ wake và tiến trình con. Độ dốc ngắn của TestKit chưa đủ kết luận về memory leak dài ngày.
3. Phân biệt fixture headless, GUI thật, GPU driver và thiết bị người dùng. Video H.264 fixture xác nhận codec software, cuộc gọi tương tác cần lượt độc lập. Ưu tiên sửa vòng đời media và lỗi bền vững SQLite trước việc hạ thêm ngưỡng font/texture khi chưa đo.

Pipeline tự động chuẩn hóa mốc SHA và phân loại P0–P3. Phần đọc log hoặc suy luận AI chỉ cần cho P0/P1 và lỗi P2 tái diễn. [Triển khai và tích hợp](REVIEW_HANDOVER.md)

# RC.10 · Kiểm chứng độ tin cậy đồng bộ

Mốc xuất phát `d36f249` trên `lite/implementation`. Dữ liệu mới là JSON tổng hợp, máy chủ loopback, SQLite tạm hoặc trong bộ nhớ. Không dùng tài khoản, khóa, gói hay nội dung thật. Không có bằng chứng giải thích mã Android `-1`. Chưa phải bản phát hành.

## Ma trận bằng chứng

| Vấn đề | Dấu hiệu trước khi sửa | Thay đổi và phép kiểm chứng | Giới hạn |
| --- | --- | --- | --- |
| Android Preview 3 | Gói lỗi lúc khởi động, sau đó lượt thủ công đi qua V2 im lặng, V1 chấp nhận và hai mã -1. Không có gói mới trong lượt | [Quan sát tại 3954fc88](https://github.com/huykhue-maker/ctdozlite/blob/3954fc88aba2fb2a7f11b41edf6fca0c7bc1cf48/HANDOVER.md). Giữ hai tiền tố ZDB4 đã có bằng chứng, kiểm tra XZ, mở lại và nhập lần hai bằng sync_v1_key_regressions | Không suy ra điện thoại đã hiện yêu cầu hoặc trình đọc ZDB4 gây lỗi |
| Thử lại V1 | Lưu dấu URL trước khi tải chặn lần nhận lại | f96a374 tách giữ chỗ và thành công. sync_protocol_regressions kiểm tra thử lại, trùng và đổi tài khoản | Không tự phát lại yêu cầu |
| Vòng đời V1 và khởi động (11) | Cùng khóa RSA cho nhiều lượt, sự kiện cũ có thể thay kết quả | 810b452 dùng kênh theo lượt. Rà lại transfer_after_login chỉ lưu khóa tạm và xếp server_refresh, không có ủy quyền nhập. Giữ bỏ qua gói ngoài lượt. Ca v1_startup_package và correlated_controls kiểm tra hủy, nhận lại và lịch sử ban đầu | Chưa có định danh theo lượt trên gói V1. Không chứng minh được tương thích mọi luồng khởi động trên thiết bị |
| Chẩn đoán V1 | Lỗi chung làm mất bước và số dòng đã ghi | d36f249 tách 8 bước. Ép lỗi ở dòng 257 rồi thử lại cho 256, 1, 0 dòng mới | Chỉ kiểm chứng ngoại tuyến |
| Định danh (6) | upload_batch không có syncId vẫn mang giá trị tự tạo | rc10_sync kiểm tra thiếu, xung đột và giữ nguyên ID. Phản hồi V2 phải có ID trùng chính xác | Không đoán ID từ phiên hiện tại |
| Cấu trúc lồng và con trỏ (7) | data.data có một điều khiển nhưng bộ đọc trả 0. Hai lớp xung đột vẫn chọn mốc 99 | rc10_sync kiểm tra con trỏ WS, lp_chat và lp_control. Đọc cùng lớp, giữ mốc khi trang hỏng hoặc mơ hồ. WS chuyển trang cho kênh trước khi lưu mốc. Trình đọc không xử lý điều khiển giữ mốc trang hỗn hợp | Việc chuyển cho kênh không phải cam kết ghi SQLite. Trang hỏng lặp lại có thể cần kết nối lại |
| GET rồi gửi tiếp (8) | Với 403, máy chủ thử nhận 2 yêu cầu V1. Mã cũ bỏ qua lỗi nghiệp vụ và V2 còn lặp GET trước POST | rc10_sync dùng loopback 403 và mã nghiệp vụ 429 cho cả hai đường. Mỗi ca chỉ có một GET, giữ lỗi có kiểu. Giữ nguyên đường dẫn, mã hóa và dữ liệu yêu cầu | Không có bằng chứng an toàn để gửi lại thao tác khởi tạo khi kết quả chưa rõ |
| Dữ liệu hội thoại (9) | Với last_ts 500, snapshot cũ thay New bằng Old và nhóm thành cá nhân. Gói cá nhân có thể ghi vào nhóm trùng mã | rc10_store kiểm tra giữ tên, cờ nhóm, mốc đọc và rollback gói sai loại ngay trong giao dịch. Không đổi schema | Bản ghi chưa có lịch sử có thể thiếu thông tin loại |
| Xung đột ánh xạ (9) | ID trần trùng giữa oneone và group luôn rơi vào loại ghi sau. Tiền tố khác cũng dùng chung giá trị dự phòng | Giữ không gian tên riêng, đánh dấu mơ hồ, không đoán mã hội thoại từ người gửi đầu tiên. rc10_store kiểm tra cả hai hướng | Phân vùng mơ hồ phải báo lỗi thay vì nhập vào sai hội thoại |
| Độ phủ (10) | Hai hội thoại có tin trong SQLite, chỉ một hội thoại đang nạp. Giao diện trước đây chỉ báo một | rc10_store đối chiếu COUNT(DISTINCT thread_id) với bộ nhớ. Đếm sau khi lưu trên worker, đếm lại GUI sau khi gộp | Gồm hội thoại có dòng tin đã lưu, không phải số tin mới hay số hội thoại trên máy chủ |
| Trạng thái V2 (1) | Worker và vòng chờ cùng ghi, đọc và dò chữ trong thông báo dịch. Thông báo lô lỗi có thể chứa từ chỉ thành công | V2Attempt giữ V2Phase. Chỉ Complete sau mốc cuối, hết hàng đợi, hết việc và 1,2 giây ổn định mới cho kết quả Ok và ACK thành công | Cửa sổ chờ không chứng minh máy chủ đã gửi hết lịch sử |
| Lỗi cuối (2) | Fixture worker cũ nhận err 900 sau 7 dòng rồi báo thành công. Một giao dịch lỗi có thể che các dòng đã ghi ở giao dịch trước | rc10_v2 kiểm tra lỗi trong và sau giao dịch, lỗi cục bộ, bỏ dở worker, cảnh báo sớm rồi nhận mốc cuối. Partial giữ 7 hoặc 256 dòng. Failed khi chưa ghi dòng nào | Đếm dòng mới, nhập trùng có thể cho 0 |
| Đọc lô lỗi (2) | Sau phân vùng hợp lệ, cả ba mẫu phân vùng hỏng, tin hỏng và trường vượt độ dài đều trả Some | malformed_partition_or_message kiểm tra cả ba phải báo lỗi. Kiểm tra biên trước khi đọc và không bỏ qua mục lỗi | Chỉ dùng protobuf tổng hợp, không xác nhận giải mã điện thoại |
| Cách ly (3) | Sau khi đặt lại, thả guard cũ kéo số việc mới từ 1 xuống 0 | Mỗi lượt sở hữu hàng đợi, khóa, phiên, ánh xạ, đếm giao dịch và mốc cuối. rc10_v2 dùng lại cùng mã và URL ở hai đối tượng. Thả guard cũ không giải phóng lượt chạy hay ghi vào lượt mới | Giao dịch đã bắt đầu có thể hoàn tất trong cơ sở dữ liệu của chính tài khoản cũ |
| Quá tải (4) | Lô 513 đẩy lô đầu ra ngoài | queue_overflow_stops_before_eviction giữ đủ 512 mục, từ chối mục mới, chặn thành công. Mỗi URL tối đa 16 KiB | Cần yêu cầu lại nếu quá giới hạn |
| Chống trùng (5) | Sau 2.050 mục, URL đầu được chấp nhận lại. Dấu ACK cũ còn dùng chung tập | Giữ tối đa 2.048 dấu SHA-256 kèm loại lô mỗi lượt. Bộ ACK cũ riêng, ngừng thêm khi đầy. rc10_v2 và sync_protocol_regressions kiểm tra trùng, bổ sung cờ cuối, thứ tự và bão hòa | Không lưu URL vào log. Không loại bỏ dấu của lượt đang chạy |
| Tương quan và thử lại (6, 7, 8, 11) | V1 thiếu mã vẫn sang Confirmed. Lô cuối V2 thiếu mã vẫn đẩy con trỏ tới 90. Lỗi chuyển dữ liệu vẫn kích hoạt thử lại khi thiếu metadata | rc10_sync, rc10_v2 giữ con trỏ, kiểm tra ID, chặn xác nhận mơ hồ và thử lại sau lỗi. Đối chiếu session_id trong dữ liệu đã giải mã, tách biệt với syncId điều khiển. V1 vẫn nhận từ chối và gói trong lượt thủ công | V1 không có mã xác nhận riêng trong mẫu. Giữ cơ chế xác nhận trên điện thoại. Không tự gửi V1 sau lỗi gửi V2 |
| Chẩn đoán (12) | Trước đây lỗi, thành công một phần và gói đến muộn có thể cùng hiện như hoàn tất | diagnostics_are_fixed_identifiers_only kiểm tra chính xác 14 chuỗi cố định. Xem RUNTIME_LOG_SPEC.md và OBSERVABILITY_MAP.md | Không ghi URL, định danh giao thức, khóa, nội dung hoặc chuỗi lỗi từ máy chủ |
| Nạp từ SQLite và ghi GUI (9) | Khi chạy Full, ba fixture mới tái hiện nhóm cũ đè tên và loại của cuộc trò chuyện trực tiếp đang hoạt động, mốc xem trước lùi từ 500 xuống 30 và bản ghi GUI cũ hạ mốc đọc 20 xuống 10 | rc10_store kiểm tra danh sách, trang đơn và nạp nhiều hội thoại. Chặn ghép chéo khi loại xung đột, so thời gian chuẩn hóa, giữ mốc đọc số theo độ dài và thứ tự chữ số. Kiểm tra mốc lớn hơn 64 bit | Không tự sửa hay xóa dữ liệu lịch sử đã xung đột. Không suy ra thứ tự cho mã không phải số |
| Gói trộn V1/V2 (6, 11) | Ở 8520aae, cả hai fixture syncmsg_info mang nhãn transfer_sync2 hoặc syncId khác lượt đều được chuyển thành BackupReady của V1 | v2_tagged_or_mixed_packages_never_reach_the_v1_importer kiểm tra hai gói mơ hồ bị chặn và mẫu syncmsgmb thông thường vẫn đến bộ xử lý V1. Bộ xử lý vẫn yêu cầu lượt đang mở | Chưa xác minh thiết bị có gửi dạng trộn này. Không tự chuyển gói sang giao thức khác |

## Nhật ký xác minh

| Commit | Phạm vi | Kết quả Linux |
| --- | --- | --- |
| `2c85f59` | Trang điều khiển, định danh, GET | 90 đạt, 2 bỏ qua |
| `54c81d5` | SQLite, ánh xạ và độ phủ | 104 đạt |
| `fd95796` | Vòng đời V2, gói lỗi, giới hạn và chẩn đoán | 96 đạt, 2 bỏ qua |
| `8520aae` | Chiều nạp SQLite và ảnh chụp GUI | 91 bài đích đạt. Lite 431 đạt, 3 bỏ qua |
| `4f6831b` | Chặn gói trộn giao thức | 67 bài đích đạt. Lite 432 đạt, Full 490 đạt. Mỗi bộ bỏ qua 3 bài đo hiệu năng. |

**Kết quả cuối.** Mã nguồn ứng dụng tại `4f6831bac23ca2220c6bbc7fef4118ca06fc70a6`. Cả 8 quy tắc kho mã và `git diff --check` đạt. Clippy thông thường hoàn tất ở cả hai cấu hình với cảnh báo. Chế độ Full `-D warnings` chưa đạt. Đối chiếu theo tệp, dòng chính, mã và nội dung sau khi loại bản trùng cho thấy 189 chẩn đoán so với 192 ở `d36f249`. Khi bỏ qua số dòng, không có nhóm cảnh báo nào tăng theo tệp, mã và nội dung. Clippy nghiêm ngặt dừng ở thư viện và kiểm thử thư viện.

Dùng Rust 1.100.1, `CMAKE_POLICY_VERSION_MINIMUM=3.5`, thư viện đã khóa và dữ liệu tổng hợp. Máy chủ thử chỉ nghe loopback. Các bài đo A/B nhật ký, SQLite WAL và phát lại SQLite có đánh dấu bỏ qua. Không suy ra tốc độ hoặc dung lượng trên điện thoại và Windows.

```sh
cargo test --locked --offline --no-fail-fast --no-default-features --features lite -- --test-threads=1
cargo test --locked --offline --no-fail-fast -- --test-threads=1
python3 scripts/check_invariants.py
cargo clippy --locked --offline --all-targets --no-default-features --features lite
cargo clippy --locked --offline --all-targets
cargo clippy --locked --offline --all-targets -- -D warnings
```

**Kiểm tra phụ thuộc.** Dùng cargo-audit 0.23.0, cơ sở RustSec `9af89d8` ngày 11/12/2026. Chạy `cargo audit --file <lockfile> --db <advisory-db> --no-fetch --no-yanked --json` theo phạm vi CI. Nhóm vulnerabilities bằng 0 cho app (691 phụ thuộc) và TestKit (97). App có 7 cảnh báo ngừng bảo trì và 2 cảnh báo unsound trên `lru 0.12.5` (`RUSTSEC-2026-0253`, `RUSTSEC-2026-0002`). Trên Linux, cây Full kéo `lru` qua `ratatui`, cây Lite không có phiên bản này. TestKit có một cảnh báo ngừng bảo trì của `chrono`. Khi bật thêm kiểm tra yanked cho app, công cụ báo `clipboard-win 5.4.1`, `pin-project-lite 0.2.17` và ba gói `serde`, `serde_core`, `serde_derive` phiên bản 1.0.229. Cần rà cập nhật phụ thuộc riêng. Không thay lockfile trong mốc này.

## Điều kiện nghiệm thu còn mở

- Kiểm tra Windows x64 đúng SHA, PE và DLL, hai ZIP, mã băm và khởi động bằng hồ sơ tạm. Không có artifact được xác nhận trong phiên Cloud này.
- Với thiết bị được cấp phép, kiểm tra lời nhắc sau đăng nhập, từ chối, đồng ý, đồng bộ lại, hủy, mất kết nối, mở lại và xác minh tin cá nhân cùng tin nhóm. Đối chiếu số đã lưu với số đang nạp. Chỉ thu mã sự kiện đã lọc.
- Chưa kết luận nguyên nhân hay xác nhận đã xử lý mã Android `-1`. Chưa đủ điều kiện phát hành RC.10.

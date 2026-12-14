# Nhevio RC.10 · Windows Preview và Runtime Log

**Phạm vi:** tiếp nối commit `6691f0b310858bafa7c4ab6c22e14cea235b516c` của `lite/implementation`. Chỉ dùng hồ sơ tổng hợp, không đăng nhập Zalo. Không sửa nhánh `main`, RC.9 hay dữ liệu người dùng. Không tạo tag hoặc phát hành chính thức.

## Phân công

| Luồng | Trách nhiệm và bằng chứng |
| --- | --- |
| A · Windows | Đối chiếu Actions và nguồn gốc gói cũ, chuẩn bị build MSVC tự động, kiểm tra gói và hồ sơ thử riêng. |
| B · Runtime Log | Tái hiện mất sự kiện, tách lỗi ghi khỏi mất trong queue, kiểm tra giới hạn và thoát. |
| C · Bất biến | Chặn callback không còn đúng chủ, không ghi dữ liệu tài khoản hay nội dung. |
| D · Đo hiệu năng | Kiểm tra độ phủ CPU/RAM trong Developer TestKit. |
| E · Chức năng | Hồi quy ghép kết quả SQLite và RAM ở tìm kiếm. |
| F · QA | Rà độc lập, tích hợp trên checkout riêng và đóng băng commit trước nghiệm thu Windows. |

## Windows x64

- [GitHub Actions của fork](https://github.com/huykhue-maker/ctdozlite/actions) ban đầu báo tạm dừng workflow. Trạng thái `active` của workflow riêng không có nghĩa fork đang chạy. API không trả lượt push hoặc dispatch tại SHA nền.
- Workflow Windows hiện khai báo `windows-2025`, đích `x86_64-pc-windows-msvc` và kích hoạt khi push mã vào `lite/implementation`. Tệp workflow Windows này không có trên nhánh mặc định `main` tại `57dea0efd3f2bb57c76c3e30a7179f9b5eb13ed7`; [điều kiện GitHub để chạy thủ công](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow) phải được thỏa mãn riêng. Những quan sát này không xác định nội dung của lần phản hồi HTTP 422 cũ. Không đổi nhánh mặc định. Owner là người trực tiếp bật Actions; không dùng runner trả phí hoặc fork khác.
- [Lượt Windows thành công trước đây](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425) là RC.7 (`0597bd8`); không phải bằng chứng cho gói RC.10 từ bản mã này. Chủ repo bật lại bằng nút chính thức. Push tài liệu đối chứng `964a2a702f636202d000f7e481ff44266f47f051` đã kích hoạt [lượt MSVC #45](https://github.com/huykhue-maker/ctdozlite/actions/runs/49228205473). Chỉ dùng artifact đúng SHA và có bằng chứng kiểm tra hoàn chỉnh; không dùng Linux để ký nghiệm thu Windows. Quy trình build không đồng nghĩa đã thử cài đặt.
- [Quy trình Codex Local](RC10_LOCAL_ACCEPTANCE.md) mô tả kiểm thử tự động và phần cần quan sát trên Windows. Thử thiết bị thật, âm thanh, DPI/IME, thông báo khi khóa, quyền xem cộng đồng, đồng bộ điện thoại và vòng đời cài đặt phải thực hiện riêng bằng hồ sơ được phép.

## Độ phủ và giới hạn

| Khu vực | Quan sát được | Chưa xác nhận |
| --- | --- | --- |
| Parse, thẻ giàu nội dung và media | Kiểm thử phân loại cục bộ và bộ đếm các công đoạn ảnh đã ghi nhận | Không đối chiếu mọi payload, không biết có hiện đúng pixel, không suy hành vi dịch vụ khi thiếu trường |
| Tin nhắn, lưu trữ và đồng bộ | Kết quả tại giao dịch, tính nhất quán lượng tin, sai loại/đích và trạng thái tại một số điểm ghi | Không chứng minh đủ lịch sử, nhận của phía bên kia hay khôi phục thành công từ một log |
| Nhóm và thông báo | Tách danh sách tường minh khỏi trường bổ sung; theo dõi quyết định và callback tại một số điểm | Không suy quyền từ số lượng, không xác nhận banner của Windows thực sự hiện, không tìm cách mở rộng danh sách |
| UI, SQLite, queue, ảnh | Callback wall time và proxy budget, SQLite begin/commit/rollback ở đường snapshot, bộ đếm ảnh và ước tính texture RGBA | Không có toàn bộ phân vị theo truy vấn, số lượng hoặc tuổi công việc ở mọi hàng đợi; không phải VRAM hay FPS |
| Tài nguyên, media và mạng | Mẫu tiến trình chính, đếm child do app sở hữu, trạng thái ứng dụng/khay và dấu hiệu reconnect | Không suy CPU/RAM toàn cây từ số child, không suy hệ thống vừa ngủ từ reconnect; chưa đo GPU engine, năng lượng hay thời điểm compositor trình bày frame |

Xem [đặc tả log](../../RUNTIME_LOG_SPEC.md) và [ánh xạ mã nguồn](../../OBSERVABILITY_MAP.md) để biết điều kiện từng bản ghi. Vắng bản ghi không đồng nghĩa không có lỗi.

## Đối chứng Developer TestKit

Nền 6691f0b, Debian 13 x86_64, Xeon Platinum 8573C, Rust 1.100.1. Trước sửa, fixture tiến trình thay đổi/thiếu thông tin cho đỉnh CPU 99% một lõi thay vì 12%; sau sửa chỉ còn 4 giây khớp trên 14 giây có khoảng, giữ cả số 0 và mẫu thô. TestKit Linux 8 đạt, 1 phép đo riêng đạt; `cargo check` và Clippy `--target x86_64-pc-windows-msvc --tests` đạt, chưa link hay chạy Windows.

`cargo test --locked --release --manifest-path tools/windows-testkit/Cargo.toml synthetic_report_export_cost -- --ignored --nocapture`: xuất 900 mẫu tổng hợp qua write_files, 1 lượt làm ấm + 51 lượt đo, 3 cặp AB/BA/AB, A là nền chỉ thêm fixture, B sau sửa. Trung vị của từng thống kê theo ba lượt: p50 12,54 → 12,44 ms, p95 16,43 → 15,59 ms; tệp 99.859 → 102.612 byte. CPU toàn tiến trình test (wait4) cho mỗi 51 lượt kèm khởi động/làm ấm 678 → 653 ms; p95 từng lượt dao động 14,29–29,42 ms, không kết luận tăng tốc. Không đo lấy mẫu Windows, giao diện, ZIP, mức sử dụng của app hay máy ASUS.

## Kiểm tra tính đúng

- QA tái hiện ba lỗi callback dịch trong fixture chạy qua `check_events`: hai phiên trùng ID có thể nhận nhầm kết quả, tin bị thu hồi có thể hiện lại nội dung dịch, và bí danh client có thể trỏ tới tin không được chọn. Bản sửa giữ ticket theo đúng phiên, loại hội thoại, ID lưu trữ và nội dung khi gửi; loại kết quả đến muộn, kết thúc trạng thái chờ khi lỗi hoặc bỏ qua. Không gọi dịch vụ dịch trong kiểm thử.
- Tìm kiếm toàn cục từng hiện lại trích đoạn SQLite sau khi RAM đã sửa, thu hồi, xóa hoặc làm hết hạn tin. Dữ liệu tổng hợp qua truy vấn SQLite thật tái hiện danh sách 6 thay vì 1; một đối chứng khác tái hiện 4 thay vì 2 ở mốc hết hạn. Bản sửa chỉ ghép theo hội thoại và ID lưu trữ, lọc theo trạng thái RAM và TTL đã biết, giữ truy vấn `from:` hợp lệ. Không đổi chính sách giữ tin đến được thu hồi. Không bảo đảm bao quát khi cả hai nguồn cùng cũ; chưa đo độ trễ gõ hoặc trạng thái trên Windows.
- Một trang SQLite có dữ liệu nhóm từng được ghép vào hội thoại cá nhân nếu cùng ID và yêu cầu GUI vẫn còn hiệu lực. Fixture dùng trang hydrate từ SQLite thật rồi đưa qua callback. Bản sửa đối chiếu cả loại hội thoại và đích trước khi ghép; kết quả bình thường đúng chủ vẫn áp dụng.
- Đối chứng thêm: nhóm trong SQLite và cá nhân đang hiển thị có cùng ID từng làm lộ đoạn nhóm ở danh sách tìm kiếm trước khi nhấp. Ghép dữ liệu và loại hội thoại trong cùng truy vấn đã giới hạn, chỉ công bố khi biết đúng chủ. Thiếu thông tin hoặc có nhiều ứng viên thì bỏ mục, không thêm truy vấn riêng cho từng kết quả.
- Runtime Log: giữ giới hạn mặc định 64 MiB và chỉ ghi cục bộ. Fixture giữ khóa chính tái hiện mất dấu `snapshot_write` và span lỗi dù ứng dụng đã phát. Hai vùng không chặn bên gửi cho phép dự phòng 16 trong tổng 256 mục chờ. Kiểm đếm riêng từ chối, thay thế, lỗi ghi, lỗi flush và giới hạn. Thử tách sink đồng bộ khỏi stress của writer thật; ca ổ đầy Linux và chậm khi thoát không phát lại bản ghi. Phiên mới bỏ tên và URL khỏi header, giữ dữ liệu lịch sử. Tóm tắt là ảnh chụp một phần, không phải cam kết ghi bền.

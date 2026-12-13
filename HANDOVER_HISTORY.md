# Bàn giao Nhevio

<a name="checkpoint"></a>
## Tiếp quản ngay · 13/12/2026

Đối chiếu HEAD của `lite/implementation` trên GitHub theo [AGENTS](AGENTS.md). Mốc trước công tắc Runtime Log là [7aa6a90](https://github.com/huykhue-maker/ctdozlite/commit/7aa6a90132ca232d3fc42810dca017daf28b2c54). Các phần sau checkpoint là bằng chứng theo thời điểm. Chỉ đọc phần liên quan.

- **Runtime Log** trên nền `97904c7`. [Kiểm thử tiến trình riêng](tests/runtime_log_preference.rs) tái hiện writer vẫn tạo tệp khi tùy chọn tắt, đã qua sau sửa. Linux Lite 453 và Full 511 đạt, mỗi bộ bỏ qua 4. Invariants 8/8. Clippy hai cấu hình thành công còn cảnh báo. [Công tắc](RUNTIME_LOG_SPEC.md) áp dụng khi thoát hẳn và mở lại. Windows còn phải kiểm tra lưu qua khay, tệp không tăng khi tắt, bật lại và ưu tiên CLI/biến môi trường.
- **Đã xác minh** ở mốc mã trên bằng fixture Linux. Đã sửa số thành viên, Dark Mode và kiểm tra tính đúng. [Kết quả và ca thử](#rc10-evidence) gồm Lite 452, Full 510 đạt. Số liệu này thuộc lượt trước.
- **Giả thuyết** về việc tăng thời gian chờ giúp V1 thành công chưa được chứng minh. [Windows local2](#local2) nhận gói sau 78,5 giây, vẫn trong ngưỡng cũ 90 giây.
- **Chưa giải quyết** gồm Android `-1`, thiếu đối chứng nhóm thật và [giới hạn bộ cài](KNOWN_ISSUES.md#setup). Setup còn ghim RC.9. Không thử gỡ trên hồ sơ cá nhân.
- **Chờ xác minh** khi tiếp tục RC.10. Dùng bản dựng đúng SHA trên Windows x64 và hồ sơ thử riêng, chạy các ca chức năng, nhóm và giao diện dưới đây. Cần thiết bị được phép để kiểm tra đồng bộ, mở lại, hủy và chống trùng. Chưa đủ điều kiện phát hành theo [chuẩn sản phẩm](PROJECT_SPEC.md#validation).

Khi bàn giao, cập nhật khối này thay vì nối thêm danh sách đọc. Giữ bằng chứng cũ theo mốc. Ghi ngắn gọn mục tiêu, SHA đã thử hoặc base và diff, môi trường, tiêu chí → phép thử → kết quả, loại review, câu hỏi mở và bước tiếp theo có thể thực hiện. Với bản dựng, ghi thêm hash và nơi xác minh artifact. Phân biệt công việc chưa push với trạng thái GitHub. Không chép log cá nhân hoặc dự đoán SHA của commit đang viết.

### Nguồn của thay đổi quy trình

Đối chiếu trực tiếp hai kho chính thức tại các revision dưới đây. Không cài hoặc nhúng framework. Tự rà soát diff tài liệu trên Cloud Linux, kiểm tra đích liên kết, lệnh với manifest và script, phạm vi thay đổi và 8 quy tắc bằng `python3 scripts/check_invariants.py`. Không build lại ứng dụng hay chạy bộ cài trong lượt này.

- [Superpowers](https://github.com/obra/superpowers/tree/522986dabe61efd8bee711a6ffe30df679cf6195/skills) cung cấp cách truy nguyên, thử đỏ rồi xanh, review theo diff và [kiểm chứng trước khi kết luận](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/skills/verification-before-completion/SKILL.md). Dùng checkpoint Git thay [hook nạp ngữ cảnh](https://github.com/obra/superpowers/blob/522986dabe61efd8bee711a6ffe30df679cf6195/hooks/session-start) để các máy và agent đọc cùng bằng chứng. Không bắt buộc worktree hoặc agent con cho mọi việc.
- [GitHub Spec Kit](https://github.com/github/spec-kit/blob/425e9b14305d3e19547f36b9371c849c96fe6a74/templates/spec-template.md) gắn tình huống với tiêu chí đo được. Dùng [kiểm tra độ phủ và mâu thuẫn](https://github.com/github/spec-kit/blob/425e9b14305d3e19547f36b9371c849c96fe6a74/templates/commands/analyze.md) và [đường sửa lỗi riêng](https://github.com/github/spec-kit/blob/425e9b14305d3e19547f36b9371c849c96fe6a74/workflows/bugfix/workflow.yml). Giữ kết quả trong tài liệu sẵn có. Không yêu cầu bộ tệp sinh tự động hay vòng duyệt lặp lại cho thay đổi nhỏ đã được phép.

<a name="rc10-evidence"></a>
## RC.10 · Tính đúng chức năng và Runtime Log

Các mốc `acf2f03` và `5d3d0c0` lần lượt sửa dữ liệu nhóm và bảng màu. Sau đó bổ sung `FUNCTIONAL_CHECK` trong cùng NHEVIO_RUNTIME.md. Xem [schema và phép đo](RUNTIME_LOG_SPEC.md) và [bảng truy vết](OBSERVABILITY_MAP.md). Dùng commit đầy đủ trên từng dòng log, không nhận diện mã qua nhãn preview.

Đã tái hiện trên dữ liệu tổng hợp tin đến làm đổi tin gửi Failed thành Read và lỗi ghi snapshot không có tín hiệu tính đúng. Bỏ suy luận đã xem chỉ từ tin đến ở cả merge_thread_into và merge_previews. Chỉ dùng mốc seen hợp lệ cho tin đã gửi đủ điều kiện. ServerAccepted hiển thị “Đã gửi”, Delivered mới hiển thị “Đã nhận”. Trả lời nhanh kiểm tra đúng phiên, đích và kết quả xếp hàng, chờ worker cập nhật tin. Snapshot cuối được ghi một lần sau khi hoàn tất hợp nhất. Lỗi ghi được đưa vào warnings và không phủ nhận dữ liệu đã COMMIT. Không đổi giao thức, xác nhận, mã hóa hoặc thời gian chờ V1.

**Kết quả Linux 13/12/2026** trên Rust 1.100.1, Cargo offline, lockfile giữ nguyên, fixture tổng hợp. Sau 103 bài nhắm mục tiêu, toàn bộ Lite đạt 452 và Full đạt 510, mỗi bộ bỏ qua 4 phép đo. Chạy riêng measure_group_events bằng executable Lite, 7 lượt × 128 sự kiện, chênh trung vị xấp xỉ 206 ns mỗi lần gọi. Cả 8 quy tắc kho mã đạt. Clippy all-targets cho cả hai cấu hình hoàn thành có cảnh báo, không dùng -D warnings. RustSec ngoại tuyến ở snapshot `9af89d8` báo 0 vulnerability và còn 7 cảnh báo unmaintained, 2 unsound, 5 yanked trong báo cáo lockfile. Đây không phải kết quả cập nhật cơ sở tư vấn trực tuyến. Không thay phụ thuộc.

### Nghiệm thu chức năng Windows x64 còn chờ

1. Dùng bản build từ checkout sạch, hồ sơ thử mới, xác minh SHA trong header và từng hàng. Kiểm tra chỉ một Runtime Log tự bật. Với dữ liệu tổng hợp, thử cả giới hạn 1 MiB và mặc định 64 MiB. Đóng sạch, kiểm tra file không vượt trần, không chứa định danh nghiệp vụ, nội dung hay lỗi thô. So với lượt tắt log. Không lấy fixture Linux làm số đo Windows.
2. Ghim, bỏ ghim và nhận tin mới trong hội thoại cá nhân và nhóm. Kiểm tra thứ tự theo pin rồi hoạt động gần nhất khi bỏ tìm kiếm. Thử gửi lỗi, có tin đến rồi nhận seen cho tin cũ. Tin lỗi và tin mới hơn mốc phải giữ trạng thái. Kiểm tra Off, Simple, Full, khóa ứng dụng, bỏ qua, mở và trả lời nhanh. Đổi tài khoản khi có popup. Không mở nhầm đích, gửi trùng hoặc báo đã gửi khi mới vào hàng đợi.
3. Trên thiết bị được phép thử, phân biệt SYNC_V1_PREPARATION_WAIT, SYNC_V1_PACKAGE_RECEIVED, SYNC_V1_DOWNLOAD_FAILED cùng mã bước, SYNC_PHONE_IMPORTED, snapshot_persist, thread_cache_write và sync_coverage. Gói local2 sau 78,5 giây chưa chứng minh tác dụng của ngưỡng mới. Không kết luận mã Android -1 đã hết. Đóng sạch, mở ngoại tuyến, kiểm tra từng tin mẫu, nhập lại cùng lịch sử và hủy rồi thử lại. Không có tin trùng, đổi loại hội thoại, mất dữ liệu hoặc callback cũ xuất bản vào lượt mới. Kiểm tra cả tổng lưu và tập đã nạp.
4. Chỉ dùng fixture để gây lỗi ghi cache hoặc mâu thuẫn SQLite. Xác minh snapshot_write failed và giao dịch đã thành công vẫn đọc lại được. Không thay đổi quyền trên hồ sơ người dùng hoặc RC.9. Chưa tạo bản phát hành RC.10.

## RC.10 · Dark Mode

TestKitFixture trên Linux Xvfb 1160 × 720 với dữ liệu tổng hợp, hai cảnh chat và settings ở cả hai chế độ. Ảnh Light khác ở thời gian động và hình xem trước Dark trong Settings. Kiểm thử tương phản fixture đã qua. Xem DESIGN_SYSTEM.md về nguồn và màu lấy mẫu.

Trên Windows x64 kiểm tra 100%, 125% và 150% DPI, chuyển Light → Dark → System, mở Settings và menu, di chuột, chọn hội thoại và kiểm tra tin đến, tin đi, thời gian, ô nhập, logo và tên ứng dụng. Đổi màu nhấn và bong bóng, khởi động lại, kiểm tra tùy chỉnh còn hiệu lực rồi khôi phục mặc định. Không nghiệm thu nếu chữ bị cắt, khó đọc hoặc màu tùy chỉnh bị ghi đè.

## RC.10 · Thành viên nhóm sau mốc 5392831

Đã tái hiện bằng dữ liệu tổng hợp ba lỗi ở bản gốc gồm ID trùng, mất tổng khi hợp nhất và danh sách rỗng có tổng bằng 0 không cập nhật. Worker cũ còn biến lỗi thành danh sách rỗng và GUI gán độ dài cho tổng. Bản sửa chỉ nhận tổng từ totalMember, giữ riêng số ID, độ đầy đủ, kết quả tải hồ sơ và chủ sở hữu lượt tải. Hai nhãn dùng chung member_summary. Không thêm phân trang. Hồi quy ở rc10_group_members và rc10_correctness_log.

Nghiệm thu Windows x64 trên hồ sơ thử riêng với nhóm được phép đối chiếu. Ghi tổng nguồn tại cùng thời điểm, mở header và ngăn thông tin, tìm theo tên rồi bỏ lọc. Tổng phải giữ nguyên, phần đã tải phải đếm ID khác nhau. Ngắt mạng khi làm mới, kiểm tra dữ liệu cũ và trạng thái lỗi. Nối lại, làm mới hai lần, chuyển tài khoản khi còn tải rồi quay lại. Chỉ kết quả mới nhất đúng tài khoản được áp dụng. Thoát sạch, mở lại ngoại tuyến, đối chiếu tổng đã xác minh và kiểm tra GROUP_ROSTER theo RUNTIME_LOG_SPEC.md. Không gửi dữ liệu nhận dạng.

<a name="local2"></a>
## RC.10 trên Windows và Android · 13/12/2026

**Người thử đã thấy đủ tin nhắn mẫu trong hội thoại cá nhân và nhóm ở lượt thứ ba.** Đây là quan sát trên một thiết bị được phép thử. Chưa nghiệm thu phát hành. Việc cần làm tiếp theo là đối chiếu **số thành viên nhóm** và hoàn tất kiểm tra mở lại, hủy và chống trùng.

### Mã đã thử

- Nhánh `lite/implementation`. Preview local2 được build trước khi commit, trên nền `c5a48ca75f6706b08a8ccc96478b8e5975c0034a`. Đã đối chiếu bản vá lúc build trùng với `git diff --binary c5a48ca..945b50b`. Hai commit mã là `5e95891` và `945b50b1df14ecac216fa5eb3e295ec980b1fffd`. Không nhận diện bản vá chỉ bằng nhãn `0.1.7-rc.10-preview.3`.
- Windows x64 MSVC, Rust 1.100.1, Lite debug, Cargo offline và lockfile đã có. Bản cuối đạt 451 bài Lite, bỏ qua 3 bài đo. Windows TestKit đạt 9, bỏ qua 2 trên cùng máy. Cả 8 quy tắc mã nguồn đạt. Đã kiểm tra PE AMD64, thông tin phiên bản, DLL app-local, lựa chọn hồ sơ Unicode, GUI và 19 tệp theo manifest ZIP sau giải nén. Các cảnh báo biên dịch vẫn còn.
- ZIP thử local2 dài 32.193.603 byte, SHA-256 `e4dbc6aec2725f31e984be3c832548294fe9d02ec2b8de327e65eb6090e9d7a5`. Nhevio.exe có SHA-256 `12a81d865db895db98acf68a636ba119ea0b3ab30acb2ced68c5c1716f11ac02`. Chỉ lưu định danh phục vụ đối chiếu. Các bản chạy thử được dọn khỏi máy theo yêu cầu. RC.9 đã cài và hồ sơ thật được giữ riêng. Chưa tạo ZIP Portable phát hành hoặc Setup RC.10.

### Ba lượt trên cùng hồ sơ thử riêng

1. V2 không phản hồi trong thời gian thăm dò, V1 được chấp nhận. Android báo đang chuẩn bị. Có `SYNC_V1_PACKAGE_RECEIVED`, sau khoảng 174 ms có `SYNC_V1_DOWNLOAD_FAILED`. Chưa xác định nguyên nhân tải lỗi. Sau đó nhiều lần `SYNC_CURSOR_HELD` đi kèm ngắt WebSocket tức thì. Fixture loopback tái hiện trang hỏng ngắt cả kênh nhận tin trực tiếp. Sau khi sửa, vẫn giữ mốc cũ, không yêu cầu trang kế tiếp từ trang lỗi và kênh khác nhận được tin.
2. local1 đã tách các mã lỗi tải và sửa vòng ngắt kết nối. Người thử đồng ý trên Android, điện thoại vẫn chuẩn bị khi Nhevio hết 90 giây. Có `SYNC_CORRELATION_MISSING`, `SYNC_CONFIRMATION_TIMEOUT`, chưa có gói mới. Không gán mọi sự kiện thiếu mã lượt cho thao tác đồng ý.
3. local2 dành một khoảng chờ gói tối đa 180 giây từ tín hiệu dương V1 đầu tiên trong cửa sổ chờ ban đầu. Tín hiệu này không cấp quyền và không được dùng làm kết quả đồng bộ. Có `SYNC_V1_PREPARATION_WAIT`, `SYNC_V1_PACKAGE_RECEIVED`, rồi `phone_sync` kết thúc với `ok=true`. Gói tới khoảng 78,5 giây sau khi V1 được chấp nhận, vẫn trong 90 giây cũ. Chưa chứng minh thay đổi thời gian là nguyên nhân thành công. V2 vẫn không phản hồi. Chưa giải thích được mã Android `-1` ở các bản trước.

### Tiếp quản

- Đường ghi đè số thành viên đã sửa ở `acf2f03`. Chưa có cặp số đối chứng trên nhóm đã báo lỗi. Dùng kịch bản Windows ở phần thành viên nhóm bên trên.
- Chưa thử mở lại **sau lần nhập thành công**, hủy giữa chừng rồi thử lại và đối chiếu từng tin mẫu không trùng trên máy thật. Chờ thiết bị được phép thử và dịch vụ sẵn sàng. Không lấy số tin mới hay số hội thoại đang nạp làm tiêu chí duy nhất.
- Xem [điều tra đã hoàn thành](RC10_SYNC_INVESTIGATION.md), [giới hạn V1](re-notes/android-v1-controls.md) và [chẩn đoán](RUNTIME_LOG_SPEC.md). Chỉ thu mã bước đã lọc. Tiếp tục giữ xác nhận Android, giới hạn dịch vụ và hồ sơ RC.9. Không sử dụng tài khoản thật trên Cloud.

## RC.10 · Các mốc sau d36f249

- Kiểm tra [ma trận bằng chứng](RC10_SYNC_INVESTIGATION.md). Đã sửa xử lý trang điều khiển lồng nhau, kiểm tra tương quan và chặn gửi yêu cầu khởi tạo lần hai sau lỗi. Đã chạy kiểm thử đích Lite cùng kiểm thử thư viện, mute và 8 quy tắc.
- Mốc lưu trữ giữ loại và tên hội thoại khi nhận ảnh chụp cũ, tách số đã lưu và số đang nạp. Linux Lite đạt 104 bài đích, gồm SQLite, backup và đồng bộ.
- Mốc V2 tách trạng thái theo lượt, giữ số dòng đã ghi khi lỗi, chặn thành công nếu thiếu dữ liệu hoặc quá giới hạn. Lite đạt 96 bài đích và thư viện, 2 bỏ qua, 8 quy tắc đạt.
- Bổ sung bảo vệ khi nạp danh sách, trang đơn và nhiều hội thoại từ SQLite. Giữ mốc đọc số lớn khi ghi ảnh chụp GUI. Sau khi tái hiện ba ca lỗi trong Full, 91 bài đích Lite và 8 quy tắc đạt.
- `4f6831b` chặn gói trộn giao thức trước khi đăng ký nhập V1. Đã kiểm tra 67 bài đích rồi chạy đủ hai cấu hình trên Linux. Lite 432 đạt, Full 490 đạt. Mỗi bộ bỏ qua 3 bài đo hiệu năng. Cả 8 quy tắc đạt.
- Clippy thường chạy xong với cảnh báo. Full `-D warnings` còn lỗi có từ trước. RustSec không báo mục vulnerabilities nhưng có cảnh báo cần theo dõi, xem [kết quả và cách chạy](RC10_SYNC_INVESTIGATION.md#nhật-ký-xác-minh).
- GitHub không trả về lượt chạy push cho `4f6831b` khi kiểm tra. Chưa xác minh Windows, chưa có ZIP hoặc SHA-256 mới, chưa phát hành RC.10. Giữ mã Android `-1` ở trạng thái chưa rõ nguyên nhân cho tới khi kiểm tra thiết bị được cấp quyền.

## Tiếp quản trên Codex Cloud ngày 13/12/2026

**Đồng bộ lịch sử cá nhân trên Android cần kiểm tra lại trên thiết bị.** Dùng nhánh `lite/implementation`, mã Preview 3 tại `b3f6629950a3917a2aa9b15e549ca3ffadf0cd0c`, bản nền `ea6bd05`. Bản chạy thử đã được biên dịch trước khi commit. Đây là mốc điều tra, chưa nghiệm thu đồng bộ thật.

### Quan sát trên Windows và Android

Trong lần thử Preview 3, giao diện báo lỗi chuyển dữ liệu V1 mã `-1`, 0 tin mới, 4 hội thoại có tin và 0 hội thoại cá nhân. Nhật ký đã được lọc tại máy. Chỉ ghi lại thứ tự các mã sự kiện, không đính kèm nhật ký hay dữ liệu tài khoản.

1. Ngay sau khi mở ứng dụng, trước yêu cầu thủ công, có `SYNC_V1_PACKAGE_RECEIVED` rồi `SYNC_V1_PACKAGE_FAILED`. Chưa biết nguồn gói và bước nào thất bại.
2. Yêu cầu thủ công ghi `SYNC_QUEUED`, lượt `server_refresh` thành công rồi có `SYNC_REQUESTED`. V2 ghi `SYNC_V2_NO_RESPONSE` và `SYNC_FALLBACK`.
3. Sau `SYNC_V1_ACCEPTED` xuất hiện hai sự kiện `SYNC_V1_ERROR_MINUS_ONE` rồi `phone_sync` kết thúc với `ok=false`. Không có thêm `SYNC_V1_PACKAGE_RECEIVED` trong lượt thủ công. Mã chấp nhận từ máy chủ chưa chứng minh điện thoại hiện yêu cầu. Chưa có bằng chứng lỗi này do trình đọc ZDB4.

### Kiểm tra ngoại tuyến sau Preview 3

- Tại `3954fc88`, ứng dụng lưu URL vào tập đã xử lý trước khi tải. Nếu nhập thất bại, lần nhận lại cùng URL bị bỏ qua. Từ `f96a374`, ứng dụng chỉ giữ dấu SHA-256 của tối đa 256 gói thành công và tách riêng các gói đang nhập. Khi tác vụ lỗi hoặc bị hủy, lần nhận lại có thể thử lại. Không tự gửi thêm yêu cầu.
- Linux Lite đạt 34 bài kiểm thử đích, 399 bài toàn bộ, bỏ qua 3 bài đo và đạt 8 quy tắc. Các bài dùng socket cục bộ cần môi trường cho phép loopback. Chưa có bằng chứng cho thấy lỗi chặn thử lại gây ra mã `-1` trên Android.
- Từ `810b452`, mỗi lượt V1 giữ kết quả riêng. Thông báo gói ngoài lượt chỉ ghi `SYNC_V1_PACKAGE_UNSCOPED`. Lỗi chuyển lặp chỉ kết thúc lượt một lần. Đóng lượt vô hiệu hóa tác vụ cũ. Phản hồi V2 có phạm vi riêng được bỏ qua khi đã chuyển sang V1. [Giới hạn ghép sự kiện và cách kiểm tra](re-notes/android-v1-controls.md)
- Linux Lite đạt 37 bài đích và 8 quy tắc. Một bài tọa độ mất 549 ms khi chạy song song, vượt ngưỡng 500 ms. Chạy tuần tự đạt 402 bài, bỏ qua 3 bài đo. Chưa kiểm tra thiết bị thật.
- Đã tách [8 mã lỗi theo bước](RUNTIME_LOG_SPEC.md) cho tải, giải mã, đọc danh mục, giải nén, tạo tệp tạm, ghép hội thoại, đọc hội thoại và lưu SQLite. Khi ép lỗi ở tin thứ 257, SQLite giữ 256 tin đã ghi. Thử lại thêm đúng 1 tin, nhập lần nữa thêm 0 tin.

- Trên Linux, cả Lite và Full đạt 40 bài đích. Toàn bộ Lite chạy tuần tự đạt 406 bài, bỏ qua 3 bài đo và đạt 8 quy tắc. Bài kiểm tra tệp nhật ký xác nhận sự kiện tạo lại tệp và bốn sự kiện đồng bộ với trường `data` rỗng.

### Việc tiếp theo

- Kiểm tra trên Windows và Android với tài khoản thử được phép. Ghi riêng việc hộp thoại có hiện không. Nếu chỉ thấy `SYNC_V1_ERROR_MINUS_ONE` mà không có `SYNC_V1_PACKAGE_RECEIVED` trong lượt, chưa có căn cứ quy lỗi cho trình đọc gói. Nếu có `SYNC_V1_PACKAGE_FAILED`, đối chiếu mã bước trước đó. Không chia sẻ URL, tên tệp từ máy chủ, nội dung, định danh hay khóa. Giữ Sync V2 và yêu cầu bằng chứng trước khi đổi giao thức. [Ghi chú Android](re-notes/android-zdb4.md)
- Preview 3 đã tách cập nhật nền khỏi thao tác thủ công, sửa cách tính tin mới, lưu tin cùng hội thoại và hỗ trợ thêm một tiền tố ZDB4. Kiểm thử Lite ngoại tuyến trên Windows x64 đạt 414 bài, 3 bài đo hiệu năng được bỏ qua, 8 quy tắc mã nguồn đều đạt. Dữ liệu tổng hợp kiểm tra mở lại và chống nhập trùng, chưa xác minh trao đổi với điện thoại thật.
- Dùng [môi trường Cloud](docs/lite/CODEX_CLOUD.md) và hồ sơ tạm. Sau khi sửa, chạy bộ kiểm thử đích bên dưới, tiếp đến toàn bộ Lite và `python3 scripts/check_invariants.py`. Trước khi kết luận thành công, cần xác nhận trên thiết bị với tài khoản thử được phép dùng, thấy tin cá nhân đã biết sau khi mở lại và không có bản trùng khi đồng bộ lần hai.

```bash
cargo test --locked --no-default-features --features lite \
  --test sync_protocol_regressions --test sync_v1_key_regressions \
  --test startup_history_regressions
```

### Mốc đóng gói RC.9 trước khi dọn các bản chạy cục bộ

Đã kiểm tra lại SHA-256 của ZIP và Setup trên Windows. Binary RC.9 từ `f0c211991b4924f4d105e432b3dbdedbff2ad273`, mã đóng gói tại `ea6bd05`, Inno Setup 7.1.1 x64. ZIP Portable có SHA-256 `b17d8841591eb961e27e4e8090bca72567d9e3e4f8ffb4b396e4f65522dbcb51`. Setup dài 22.888.943 byte, SHA-256 `1bc64601385ec3333a87b9b5b3330cc5496a4c2f27fe5e592f17d5b87341cef8`. Các tệp đóng gói không đi kèm Git. Muốn đóng gói lại đúng RC.9 phải có đúng ZIP đã ghim. Không chạy thử gỡ cài đặt trên hồ sơ cá nhân.

## Mốc tiếp quản

| Nhánh hoặc commit | Vai trò |
| --- | --- |
| `main` tại `57dea0efd3f2bb57c76c3e30a7179f9b5eb13ed7` | Upstream cố định của lần tiếp quản. |
| `lite/windows-baseline` tại `7914f34` | Baseline Windows Full và collector PowerShell 5.1. [Build và 427 test Windows](https://github.com/huykhue-maker/ctdozlite/actions/runs/48746723820) · [Smoke collector](https://github.com/huykhue-maker/ctdozlite/actions/runs/48749377506) |
| `lite/implementation` tại `c145986` | Đầu nhánh tiếp quản với 13 commit sau `main`. CI build PE AMD64, tạo ZIP và kiểm tra FFmpeg bằng video tổng hợp. 371 test đạt và hai test lỗi. [Lượt CI cũ](https://github.com/huykhue-maker/ctdozlite/actions/runs/48754210009) |
| `6783192` và `c3b97d3` | Khôi phục chẩn đoán lỗi cú pháp lưu trữ, kiểm tra nút tài liệu theo edition và yêu cầu test thành công để xuất bản artifact. Windows đạt 374 test. [Lượt CI Windows Lite](https://github.com/huykhue-maker/ctdozlite/actions/runs/48758404353) |
| `5a7ba6c` | Vá RSA trong đường Sync V1 và thêm fixture offline. Windows MSVC x64 đạt 375 test, kiểm tra PE AMD64, `--version` và fixture H.264. Linux đạt 356 test Lite và 416 test Full. [CI cuối](https://github.com/huykhue-maker/ctdozlite/actions/runs/48759823455) |

## Phase 3

- Cargo giữ Full mặc định. Lite biên dịch riêng, giữ GUI, dữ liệu phiên, chat, tệp, gọi, thông báo và Sync V2. Graph Windows MSVC normal/build ở `5a7ba6c` có 336 crate theo cặp tên và phiên bản ở Lite và 467 ở Full.
- Lite tránh nạp TUI, Rhai, lịch gửi, API cục bộ, xem trước tài liệu và updater. Sync V2 vẫn kéo Wasmtime 50.0.4 và Cranelift 0.137.4. Runtime cần module Wasm từ bản Zalo PC cài tại chỗ hoặc nguồn cục bộ đáng tin theo [hướng dẫn chạy Lite](docs/lite/RUN_LITE_WINDOWS.md).
- Các commit trước đó đã nâng Tokio lên 1.54.1, serde_json lên 1.0.157, rusqlite lên 0.41.1 và SQLite bundled qua libsqlite3-sys 0.39.1. Nhánh giữ luồng đọc blob backup, giới hạn đầu vào Wasm ở 16 MiB và chuẩn hóa tên tải xuống để tránh ký tự đường dẫn và tên thiết bị Windows. Windows giữ DPAPI cho khóa dữ liệu phiên.
- Hai lỗi CI ở suite thư viện và CLI tái hiện trên Linux Lite. Sau khi sửa, GUI mở trong Xvfb bằng hồ sơ tạm. Các cờ API của Full bị từ chối trước khi tạo thư mục dữ liệu. Sau bản vá RSA, Linux Lite đạt 356 test và 8 invariant gồm fixture tái sử dụng khóa Sync V1.
- RustSec ở snapshot `9af89d8` báo 0 advisory dạng vulnerability cho lockfile sau khi nâng RSA từ 0.9.10 lên 0.10.0. Đường Sync V1 giữ RSA-2048, PKCS#8 và PKCS#1 v1.5. Ba cảnh báo unmaintained còn trong đồ thị Lite gồm `audiopus_sys`, `chrono` và `ttf-parser`. Cảnh báo `lru` thuộc Full. [RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html)

## Bằng chứng kích thước và phần còn lại

| Kết quả Windows đã ghi nhận | EXE | ZIP portable |
| --- | ---: | ---: |
| Baseline upstream | 76.577.280 B | 34.366.400 B |
| Lite tại `c145986` | 55.171.584 B | 26.076.280 B |
| Lite tại `5a7ba6c` | 55.239.168 B | 26.164.479 B |

Gói Windows Lite hiện tại giảm khoảng 28% dung lượng EXE và 24% dung lượng ZIP so với baseline. File `zalo-lite-0.1.7-beta-windows-x64-portable.zip` bên trong artifact có SHA-256 `f5211a3fefa720e85037a9b9c78d0668023d63a697ea31704e8ed839dae174a2`. EXE thử nghiệm chưa ký số và artifact hết hạn ngày 18/12/2026. [Tải portable x64](https://github.com/huykhue-maker/ctdozlite/actions/runs/48759823455/artifacts/16509673626)

Các profile thử nghiệm cho EXE lần lượt là opt-level s 45.869.568 B, fat LTO 52.928.512 B và thin LTO 55.773.696 B. Giữ release mặc định cho đến khi đo độ trễ và tài nguyên trên ASUS. Chỉ chạy lại ma trận qua `measure_profiles` khi cần so sánh.

- Trên ASUS, kiểm tra chat cá nhân và nhóm, ảnh/tệp, tray/notify, Sleep/Wake và vòng đời tiến trình thoại/video với dữ liệu được phép dùng. FFmpeg cài app-local theo hướng dẫn và checksum đã ghim.
- Chạy collector để so cùng kịch bản, đặc biệt idle/tray, cuộc gọi và sau cuộc gọi. Chưa có số đo RAM, CPU hoặc pin trên laptop. [Hướng dẫn benchmark](docs/lite/BENCHMARK_WINDOWS.md)
- Bắt đầu phiên tiếp theo bằng cách fetch và checkout `lite/implementation`, đọc kết quả CI của đúng SHA rồi chọn hạng mục còn thiếu. [Phạm vi](PROJECT_SPEC.md) · [Script thiết lập Windows](docs/lite/setup-windows.ps1)

## Phase 4 — Windows TestKit

Bản bàn giao là `ZaloLite-Windows-x64-TestKit.zip` từ `5227b92`, kích thước 31.137.479 B. SHA-256 `df4fb71c68718eb90a4e96f12bcc881af32932d929370d719872a78931971943`. Artifact hết hạn ngày 18/12/2026. [Tải ZIP TestKit trên GitHub Actions](https://github.com/huykhue-maker/ctdozlite/actions/runs/48769382248/artifacts/16515492466)

- `588ac72` đưa Quick online, Offline Test, Hardware Profiler, báo cáo schema 1 và ZIP tích hợp lên Windows CI. Gói đầu tiên qua 375 test Lite và kiểm tra TestKit trong thư mục Unicode. [Artifact mốc đầu](https://github.com/huykhue-maker/ctdozlite/actions/runs/48766806471/artifacts/16513749565)
- `538dbcd` thêm CPU efficiency classes, DXGI/D3D11, bus lưu trữ và counter I/O toàn hệ thống. `6907eb2` thêm Media H.264 và kiểm tra phần mềm bằng đúng fixture trong Windows CI. [CI Media](https://github.com/huykhue-maker/ctdozlite/actions/runs/48767851504)
- `d61b640` thêm Real Usage, Comparison và Battery có marker. `0025a67` thêm Full với harness offline riêng. `e8eaea3` ghép cặp các workload tương tác. `d4218d6` kiểm tra và đóng gói runtime app-local. `5227b92` thêm thống kê từng pha và đề xuất theo dữ liệu máy. [CI gói đầy đủ](https://github.com/huykhue-maker/ctdozlite/actions/runs/48769382248)
- TestKit có Cargo manifest và lockfile riêng. Tùy chọn `testkit-fixtures` chỉ mở thêm bin harness. Dependency của Lite giữ nguyên. Dashboard và `AI_HANDOFF.zip` dùng các trường đã chọn, loại các tệp hồ sơ khỏi export. [Cách dùng TestKit](tools/windows-testkit/README_VI.md)
- Startup là thời gian đến cửa sổ đầu tiên. Kiểm tra checksum và phiên bản có thể làm ấm cache tệp, nên mốc đầu của Quick là lần mở với hồ sơ mới. Trên ASUS, chạy Quick trước, sau đó chọn Full hoặc Media theo mục tiêu. Real Usage và So sánh dùng tài khoản thử nghiệm do người dùng thao tác. Battery cần chạy trên pin với màn hình và tải nền ổn định. Kiểm tra microphone, camera, tray và độ trễ giao diện trên máy thật.
- Các giới hạn còn lại gồm nhãn P/E/LP, WDDM hoặc codec chưa xác minh, nhiệt độ tin cậy, network/context switch/frame counters theo tiến trình và điện năng riêng của app. Báo cáo dùng `null` và lý do khi nguồn đo thiếu. Quy trình so sánh dung lượng ghi kích thước EXE. CI chỉ xác minh pipeline, quy trình nghe gọi và hiệu năng thực tế vẫn cần đo trên ASUS.

## Phase 5–6 — TestKit 1.1.0

- Đối chiếu 892 mẫu trong bảy gói Phase 4. Đã xác định lỗi điều kiện nhận diện tray, cách báo trùng timeout và việc ghép Working Set từ hai nguồn. Chưa có quan sát xác định nguyên nhân của mọi timeout trên ASUS. [Phân tích bộ đo](docs/lite/phase-5-6.md)
- Bản mới đo cùng lúc Working Set và Private Working Set, lấy mẫu counter chậm ở worker, tách làm ấm và idle ổn định. Chế độ So sánh gắn vào cửa sổ Zalo đang chạy. Express và Real Usage cho phép lặp nhanh các chặng cần xác minh.
- Snapshot JSON dùng dữ liệu mượn và ghi theo luồng. Luồng render cuộc gọi giữ khung hình mới nhất và giảm repaint khi cửa sổ cuộc gọi thu nhỏ. Chưa có phép đo ASUS sau thay đổi.
- Dùng Express và Quick, sau đó lấy ba phút logged-in idle và post-media/post-call. Đính kèm báo cáo đã gộp nếu đo nhiều lượt. [Cách dùng TestKit 1.1](tools/windows-testkit/README_VI.md)

### ZIP đã xác minh

Bản `e647d46` xuất `ZaloLite-Windows-x64-TestKit.zip` (32.606.163 byte), gồm `ctdozlite.exe` 55.259.136 byte và TestKit 1.1.0. SHA-256 `72f81b2213341b78f27599141e30c7b8ccf6f6ef29ab1d8766a2559728f31296`. Artifact hết hạn ngày 18/12/2026 lúc 13:36 UTC. [Tải ZIP](https://github.com/huykhue-maker/ctdozlite/actions/runs/48791995509/artifacts/16525074864)

- Windows MSVC x64 qua 377 test Lite và 8 test TestKit. Hai ca trợ giúp được fixture gọi riêng. CI xác minh PE/DLL, launcher từ thư mục Unicode, manifest, ZIP báo cáo, SQLite/render dữ liệu tổng hợp, H.264 software và cú pháp PowerShell 5.1. Pha lấy mẫu nhanh chậm nhất của fixture là 12 ms. [Windows CI cuối](https://github.com/huykhue-maker/ctdozlite/actions/runs/48791995509)
- Mốc A `4807ccc` ghi nguồn gốc sai lệch đo. Kiểm tra giới hạn timer của CI bị lỗi ở mốc này và được sửa ở mốc B `51bdae6` cùng thay đổi snapshot và fixture. Mốc C `43c22cc` kiểm thử giảm backlog khung hình và repaint. Mốc D `a3e4967` và `e647d46` hoàn chỉnh gói TestKit. [CI mốc A](https://github.com/huykhue-maker/ctdozlite/actions/runs/48790269028) · [CI mốc B](https://github.com/huykhue-maker/ctdozlite/actions/runs/48790797816) · [CI mốc C](https://github.com/huykhue-maker/ctdozlite/actions/runs/48791076808)

## Phase 6.1 — TestKit 2.0.0

- Chọn Express, Standard hoặc Deep rồi nhấn Bắt đầu. Lượt mặc định hoàn thành hoặc hủy đều xuất phần kết quả đã có vào Reports/AI_HANDOFF_ALL.zip. Dashboard từng lượt vẫn được lưu riêng. [Hướng dẫn TestKit](tools/windows-testkit/README_VI.md)
- Kế hoạch trong orchestrator điều phối phần cứng, kiểm tra gói, startup, cửa sổ và khay, fixture, codec và xuất báo cáo. GUI nhận sự kiện mẫu và kết quả theo chặng. Windows Job Object giới hạn thao tác và dọn dẹp ở cây được mở riêng. Khôi phục từ khay và thoát đi qua stdin riêng của hồ sơ tạm.
- Fixture có 512 hội thoại, ba mức SQLite 1.000/10.000/50.000 tin nhắn, trang lịch sử 240 tin, dựng danh sách/cuộn, 16 avatar tổng hợp, decode PNG, đường cắt khung RGBA và mã hóa MP3 production. Chặng media nhả texture handle rồi đo idle. Fixture gọi H.264 khi FFmpeg app-local có sẵn.
- Lượt fixture chạy đủ ba dataset trên Linux với màn hình ảo đã xác nhận worker kết thúc và texture handle được nhả. Windows CI dùng tuyến headless để xác minh ZIP, dữ liệu tổng hợp, FFmpeg và xuất báo cáo khi hủy. Kiểm chứng DPI, thao tác cửa sổ/tray của Lite và thời lượng từng chế độ trên laptop Windows. Phạm vi không bao gồm tài khoản, cuộc gọi thật, hoặc việc driver thực sự trả bộ nhớ GPU.

### Điểm tiếp quản

- **ZIP đã xác minh từ `8800868`** có 32.992.925 byte và SHA-256 `153e06c6f6163157857a14c2988e39e5b5e0c2834ffd9ba15399c509c3c86057`. GitHub ghi hết hạn ngày 18/12/2026 lúc 21:24 giờ Việt Nam. Checksum đo trên runner khớp digest của artifact. [Tải Zalo Lite và TestKit 2.0 x64](https://github.com/huykhue-maker/ctdozlite/actions/runs/48800245196/artifacts/16530553387)
- `8800868` mặc định chọn Standard và dừng timer GUI khi lượt đo kết thúc. Báo cáo giữ các kết quả đã thu, phân biệt lỗi watchdog với tiến trình thoát bất thường và ghi SKIP cho Real Usage.
- Windows MSVC x64 qua 377 test Lite và 8 test TestKit. Hai test trợ giúp nằm trong ca kiểm tra cây tiến trình. Pipeline kiểm tra PE/DLL, đường dẫn Unicode, dữ liệu tổng hợp, H.264 software và bàn giao khi hủy trước khi chạy hoặc sau khi xác minh gói. Lấy mẫu nhanh chậm nhất trong fixture collector là 4 ms trên runner. [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48800245196) · [Build và test logs](https://github.com/huykhue-maker/ctdozlite/actions/runs/48800245196/artifacts/16529998092)
- Linux Cloud qua 358 test Lite, 5 test TestKit, 8 invariant và Clippy nghiêm ngặt cho mã TestKit target Windows. Fixture đồ họa trên Xvfb đi qua cả ba dataset và 16 avatar, ghi 953 lượt cập nhật, nhả texture handle và kết thúc worker. [Tái tạo Codex Cloud](docs/lite/CODEX_CLOUD.md)
- Trên ASUS, giải nén vào thư mục có quyền ghi, mở `RUN_TEST.cmd` và chạy Standard. Gửi lại `Reports/AI_HANDOFF_ALL.zip` khi hoàn tất. Xác minh cửa sổ tương tác, khay, DPI, thời lượng, GPU và thiết bị âm thanh/video trên Windows thực. Ca gọi hoặc nhắn tin với người khác cần lượt Real Usage riêng có người tham gia đồng ý.

## Nhevio Release Candidate

- Nhánh `lite/implementation` tiếp quản từ `52898be` đã xác minh. Artifact ổn định trước đổi tên ở mốc `8800868`.
- Nhevio giữ crate, app ID, thư mục dữ liệu, khóa single-instance và schema của ctdozlite. Gói đổi tên EXE trong bước staging. Launcher chạy từ gốc gói và About giữ ghi công upstream.
- Mốc B ở `7fc8733`. [Windows CI mốc B](https://github.com/huykhue-maker/ctdozlite/actions/runs/48811829601)
- ZIP Nhevio đầu tiên đã qua Windows CI tại `7fc8733` có 32.884.339 byte. SHA-256 `5fcb011a3063d4923d343400b95d2fbb86934012f8875df7b431bab70a79c1c9`. Artifact hết hạn ngày 18/12/2026 lúc 22:27 giờ Việt Nam. Mốc này qua 377 test Lite, 8 test TestKit và kiểm tra giải nén dưới đường dẫn Unicode. [Tải ZIP mốc B](https://github.com/huykhue-maker/ctdozlite/actions/runs/48811829601/artifacts/16537484857)
- Bảy báo cáo có sẵn thuộc TestKit 1.0.0. ZIP TestKit 2.0 gốc chưa có trong workspace. [Baseline](PERFORMANCE_BASELINE.md) · [Lộ trình](ROADMAP.md) · [Thiết kế](DESIGN_SYSTEM.md) · [Việc còn xác minh](KNOWN_ISSUES.md)
- Mốc C thêm palette xanh ngọc, đăng nhập hai cột thích ứng, nhãn điều hướng, màn hình chat trống và sửa lỗi URL yêu cầu đăng nhập từng xuất hiện trên giao diện. Hai regression bảo đảm giao diện không phản chiếu dữ liệu lỗi nhạy cảm. Phần bố cục được kiểm tra trên màn hình ảo Linux, còn Windows DPI và phiên đăng nhập thật cần kiểm tra riêng.
- Mốc D chuyển sáu texture phản ứng sang lần mở workspace và dùng một kết nối SQLite khi đọc nháp/nhắc việc. [Phương pháp và số đếm](PERFORMANCE_BASELINE.md)
- Mốc E bổ sung Eco, Balanced và Performance trong Cài đặt → Giao diện. Chính sách chỉ điều chỉnh animation và ngân sách texture theo tín hiệu bộ nhớ/nguồn điện. Không tự đổi codec hoặc cấu hình hệ thống. Chạy Standard theo cùng nguồn điện và từng profile trước khi kết luận lợi ích. [Chính sách hiệu năng](PERFORMANCE_BASELINE.md)
- Mốc F giữ backoff và recovery hiện có, thêm chẩn đoán cục bộ tùy chọn bằng `--diagnostics`, với giới hạn 128 KiB và dữ liệu theo danh sách cho phép. SQLite quick_check được thực thi trên fixture, còn kiểm tra mạng đổi tuyến, Sleep/Wake, phiên thật và vận hành dài ngày cần Windows thực.
- Ảnh chụp giao diện cho thấy nút tạo mã QR có thể nằm dưới nếp cuộn của cửa sổ hẹp. Nhevio dùng bố cục đăng nhập gọn theo chiều cao cửa sổ tính bằng DIP, giữ cuộn cho kích thước thấp hơn. Ca này cần đối chiếu ở DPI 180% trên ASUS.
- TestKitFixture dùng bảng màu trùng với nền thực tế của egui. Ca regression đạt ngưỡng tương phản 4,5:1 cho chữ trong cả giao diện sáng lẫn tối. README của ZIP hướng dẫn mở ứng dụng, chạy Standard và tìm tệp bàn giao.
- Thông báo và nhãn tiêu đề cửa sổ dùng tên Nhevio cả khi số tin chưa đọc đổi. ID nội bộ của khay vẫn dùng giá trị cũ để tương thích. Đo kiểm thông báo thực tế trên Windows bằng tài khoản thử nghiệm.

### Bản Windows x64 đã xác minh

- Bản portable Nhevio `v0.1.7-rc.1` tại `da16ddbdd57f23c77673fdec8f877cf0e996417b` có 32.926.732 byte. SHA-256 `e16f575d107ac806f358a2350f7375fa1e8cf11d9016fed32dbc1abf1949a04f` đo trên runner khớp digest của artifact. Hết hạn ngày 18/12/2026 lúc 22:50 giờ Việt Nam. [Tải Nhevio Windows x64 Portable](https://github.com/huykhue-maker/ctdozlite/actions/runs/48816437493/artifacts/16540174348)
- Windows x64 qua 385 test Lite và 8 test TestKit. Hai helper TestKit được gọi từ ca kiểm tra cây tiến trình. CI xác minh PE, DLL, hồ sơ/migration, đọc script trong PowerShell 5.1, đường dẫn Unicode, SQLite, H.264 tổng hợp và ZIP bàn giao kể cả khi hủy. Collector fixture có lần lấy mẫu nhanh lớn nhất 8 ms trên runner. [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48816437493)
- Bản dự phòng tại `f2eb1b5` có 32.928.612 byte và SHA-256 `6dbc80a8677d3babcc8ef0514b473cd9a152c8a1fe26cce0530f1cb02a924a83`. [Tải bản dự phòng](https://github.com/huykhue-maker/ctdozlite/actions/runs/48814765687/artifacts/16539996859)

### Xác minh cục bộ và bước tiếp theo

- Mốc mã nguồn `da16ddb` qua Cargo check, 366 test Lite và 426 test Full trên Linux. TestKit qua 5 test host và Clippy cho target MSVC x64. Fixture Xvfb riêng tại `f2eb1b5` đi qua 512 hội thoại, các tập 1.000/10.000/50.000 tin, SQLite quick_check, media tổng hợp, nhả texture handle và kết thúc worker.
- Xvfb xác minh nút tạo mã QR còn hiện ở cửa sổ hẹp 642 × 580 DIP tại các tỷ lệ mô phỏng 125%, 150%, 175%, 180% và 200%. Các ảnh này xác minh bố cục egui trên màn hình ảo Linux. Windows DPI, 120 Hz, bộ gõ tiếng Việt, khả năng truy cập và hiệu năng cuộn cần đối chiếu trên ASUS.
- Tái tạo môi trường bằng script Cloud hoặc Windows đã lưu trong kho. Dùng workflow Windows x64 và chỉ chọn artifact có CI thành công trùng SHA mã nguồn. [Thiết lập Cloud](docs/lite/CODEX_CLOUD.md) · [Thiết lập Windows](docs/lite/setup-windows.ps1)
- Kiểm toán RustSec cho hai lockfile và target Windows x64 tại cơ sở dữ liệu `9af89d8` ghi 0 vulnerability. Các cảnh báo dependency chưa được bảo trì hoặc đã rút vẫn còn. Hai cảnh báo unsound của `lru 0.12.5` đến từ `ratatui` trong Full. Cây Windows Lite không có crate này.
- Chạy Standard trước trên ASUS và lưu `Reports/AI_HANDOFF_ALL.zip`. Sau đó kiểm tra riêng đăng nhập thử, lưu phiên, lịch sử, gửi ảnh/tệp, mất mạng, Sleep/Wake, cuộc gọi, tài nguyên sau cuộc gọi và thoát. Ưu tiên các cặp đo logged-in idle và post-call idle có cùng nguồn điện và trạng thái màn hình.
- Những màn hình soạn tin, cuộc gọi và xem ảnh đang dùng theme chung. Kiểm thử chức năng và bố cục các màn hình này trên Windows trước khi đổi hành vi hoặc mặc định media. Chỉ cân nhắc đổi Wasmtime, codec, worker và cache đã đăng nhập sau khi có baseline tương ứng. Installer để sau khi thẩm định portable.

## RC.2 — Kiểm toán và dữ liệu TestKit

- Đã tích hợp ba commit audit từ `review/independent` bằng cherry-pick: SQLite rollback sau COMMIT lỗi, peak bộ nhớ chỉ dùng mẫu đủ tiến trình, và workflow kiểm toán theo diff. Regression SQLite và 6 TestKit test đều đạt trên Linux. Artifact RC.1 phía trên vẫn là bản đã xác minh trong lúc làm RC.2. [Kiểm toán gốc](https://github.com/huykhue-maker/ctdozlite/blob/review/independent/INDEPENDENT_REVIEW.md)
- Đã nhận và đọc tệp ZIP TestKit 2.0.0 chế độ Deep với 712 mẫu, được giữ riêng ngoài Git. Mẫu idle đủ tiến trình 45/45, median Private Bytes 76,62 MiB, median Private Working Set 45,23 MiB, CPU idle khoảng 0,0176% toàn máy. Cửa sổ đầu xuất hiện sau 37 ms và phản hồi thông điệp cửa sổ sau 552 ms. Hai lần thoát trả exit 0 và Job Object trống. Đây là hồ sơ tạm và fixture tổng hợp. FFmpeg và ca dùng tài khoản đã được bỏ qua, nên không suy ra được RAM sau đăng nhập hoặc vòng đời tiến trình khi gọi thật.
- RC.2 bỏ log sync raw và fallback ghi ở thư mục tạm. Lite dùng chẩn đoán giới hạn và không bật trace thô của call/media/reaction kể cả khi đặt biến môi trường. Full chỉ bật trace thô khi chủ động đặt `ZALO_SENSITIVE_TRACE=1`. Tệp log do bản cũ tạo có thể còn dữ liệu riêng tư, giữ chúng khỏi báo cáo chia sẻ.
- Chờ WebSocket bắt tay và xác thực có deadline. Watchdog dùng lại tín hiệu thức dậy để quay vòng kết nối mà giữ cursor. Quyền sở hữu sender ngăn việc dọn socket cũ làm mất trạng thái socket mới. Preview, webcam và decoder có tiến trình được giám sát ngoài pipe. Fixture tiến trình im lặng xác minh hủy giải phóng lần đọc đang chờ. Trên Windows, Quit chờ writer cài đặt và codec với deadline, và GUI nhường lượt vẽ khi xử lý đợt sự kiện dài. Sleep/Wake và camera thật vẫn cần thử trên thiết bị.

## RC.3 — Giao diện

- Có fixture dùng widget production cho hội thoại, đính kèm, xem ảnh, cuộc gọi, Cài đặt và toast. Fixture dùng thư mục hồ sơ mới và không khởi động worker phiên. Đã chụp trên Xvfb ở cả giao diện sáng/tối và scale mô phỏng đến 180%. [Cách tái tạo](DESIGN_SYSTEM.md)
- Ảnh chụp phát hiện thanh đính kèm bị cắt cạnh hủy, chữ sáng trên nút bạc hà, điều khiển micrô chạm mép dưới, hai nút đóng ảnh và nhóm font Settings chồng nhau. Đã sửa theo bố cục hẹp và thêm focus cho điều khiển tự vẽ. Regression tương phản của fixture đạt. Thông báo hệ điều hành, gửi tin/tệp thật, IME và thiết bị âm thanh/video cần kiểm tra trên Windows bằng hồ sơ được phép dùng.

### Artifact dự phòng đã qua CI

- `v0.1.7-rc.2`, commit `41f253e`, 32.893.988 byte. SHA-256 `07c48da8c760d3da33ec5026615bcaf06b93667a46326138eb7a9a03459112f7` khớp digest Actions. Windows qua 388 test Lite và 9 test TestKit. Hết hạn ngày 18/12/2026 lúc 23:33 giờ Việt Nam. [ZIP RC.2](https://github.com/huykhue-maker/ctdozlite/actions/runs/48824059979/artifacts/16544582916) · [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48824059979) · [Audit tự động](https://github.com/huykhue-maker/ctdozlite/actions/runs/48824059808)

## RC.4 — Gộp giao diện, tối ưu và phân phối

- Lượt Windows của RC.3 tại `16e218b` lỗi biên dịch vì nhánh rút gọn metadata ảnh trả `Cow` và nhánh còn lại trả `String`. Sửa kiểu và gộp giao diện với RC.4 để tránh đóng gói một ZIP trung gian. [Lượt RC.3](https://github.com/huykhue-maker/ctdozlite/actions/runs/48825761109)
- Wasmtime giữ module khi đợt sync hoặc batch còn hoạt động, rồi nhả cache ở cuối. SQLite page sync giữ read-point và vanish đã lưu, còn snapshot giao diện chỉ ghi cache khi DB thành công và thế hệ tài khoản còn trùng. RTCP chế độ thường chỉ nhận diện keyframe feedback. [Phép đo và giới hạn](PERFORMANCE_BASELINE.md)
- Gói portable xác minh trường nhà phát triển/ghi công trong PE, phát hiện phiên bản từ PE và kiểm tra với CLI. Tài liệu hướng dẫn cập nhật cạnh nhau, sao lưu và khôi phục cùng người dùng Windows. Installer per-user được hoãn đến khi portable được chấp nhận và có điều kiện kiểm chứng riêng. [Hướng dẫn](docs/lite/RUN_LITE_WINDOWS.md)

## RC.5 — Kiểm chứng gói và hồ sơ phục hồi

- Preflight gói đã giải nén kiểm tra giấy phép, logo, icon, manifest và thông tin phiên bản. EXE xác minh chọn đúng hai thư mục hồ sơ Unicode riêng cho bản gốc và bản sao phục hồi. Đây là ca chọn đường dẫn có kiểm soát. Regression migration và session vault vẫn chạy trong Windows CI, còn khôi phục tài khoản người dùng thật được kiểm tra tại chỗ.
- Lite tắt trace bảng ghim và dùng lỗi tải ghim theo nội dung cố định. Tài liệu bảo mật nêu cách giữ riêng nhật ký cũ và bản sao DPAPI. RC.5 vẫn dùng một ZIP portable và không có bản phát hành công khai.
- Ca thử bàn phím Xvfb cho thấy ban đầu Tab không làm hiện focus trong Cài đặt. Đưa focus vào mục đang chọn khi mở đã sửa ca đó. Ảnh sau hai lần nhấn Tab có viền focus chuyển sang mục khác và Escape đóng bảng. Ca này chạy với hồ sơ tổng hợp, không khởi động worker kết nối.
- Kiểm tra kích thước phát hiện ZIP RC.4 tăng lên 52.699.038 byte dù EXE ứng dụng giảm nhẹ. Đã tách preview vào feature `testkit-ui-preview` chỉ bật khi phát triển. Linux debug cho thấy fixture từ 171.044.008 byte giảm còn 45.993.120 byte khi build chỉ cho benchmark. Windows ghi riêng kích thước ba EXE trong CI để đối chiếu.

## Nhật ký runtime và phân phối riêng

- [Yêu cầu phát triển và Self-Diagnostic Log](DEVELOPMENT_REQUIREMENTS.md) lưu phạm vi, điều kiện an toàn, checklist và thứ tự các mốc. Dùng `git rev-parse origin/lite/implementation` để lấy SHA đầy đủ của nhánh. Artifact luôn đối chiếu SHA checkout trong Windows CI.
- Bản RC.5 cuối có artifact Windows xanh tại `9be9707`, 52.675.882 byte, SHA-256 `2163a8099594a0873175f71180aae6224da38f0adab610725d9d4f545871d754`. Bản này còn TestKit chung. [ZIP dự phòng](https://github.com/huykhue-maker/ctdozlite/actions/runs/48827798480/artifacts/16546912335) · [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48827798480)
- Checkpoint runtime đang thay `diagnostics.ndjson` bằng nhật ký Markdown có provenance và tách ZIP TestKit. Mỗi lượt dùng hồ sơ riêng và không lưu báo cáo cá nhân trong Git.
- Checkpoint mã runtime ghi file trong hồ sơ Lite theo lô với giới hạn 64 MiB, provenance từ build, loại trừ dump và raw dev trace của Lite. Hook GUI, SQLite, kết nối, Wasmtime và cleanup dùng enum/số. [Schema và cách lấy log](RUNTIME_LOG_SPEC.md) · [Ánh xạ mã nguồn](OBSERVABILITY_MAP.md)
- Linux đã qua lượt regression Lite đầu tiên sau khi thay logger. Windows x64 cần xác minh các API mới và quy trình split package. Công việc kế tiếp gồm ZIP riêng, đo bật/tắt, smoke log tổng hợp và bổ sung coverage cho queue, media và sync.
- RC.6 chuẩn bị hai artifact độc lập. ZIP daily chỉ có App, launcher, hướng dẫn và manifest. ZIP Developer TestKit có bản App cùng commit, fixture và công cụ đo. Workflow giải nén, xác minh từng checksum và chạy từ đường dẫn Unicode trước khi upload.
- Thử Cargo check chéo toàn bộ trên Cloud Linux dừng ở `ring` vì thiếu MSVC `lib.exe`. Dùng Windows Actions làm nguồn nghiệm thu full build. Có thể type-check riêng API native bằng crate không kéo C toolchain.
- Bản RC.5 gọn từ `84d016b` đã qua CI Windows. ZIP 32.845.529 byte, SHA-256 `b289e6f77177e4e7224df22a2f6ac884f37ac1c66ed7c581c9c2aac4640b54b8`. Bản đã xác minh này vẫn gộp TestKit và là lựa chọn dự phòng hiện tại. [ZIP](https://github.com/huykhue-maker/ctdozlite/actions/runs/48829081726/artifacts/16546064036) · [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48829081726)
- Lượt Lite tại `5ea5a44` phát hiện test parser đếm JSON phần cứng trong header như một event. Parser regression giờ chỉ nhận object có `event`, giữ nguyên header và không bỏ test. Sáu regression runtime đã đạt trên Linux, gồm tám producer đồng thời, buffer giới hạn và flush khi thoát. Crate kiểm tra riêng API runtime cũng qua `cargo check` target Windows MSVC x64.
- Instrumentation thêm span Sync V2 theo lô, network, decode, transform/persist và hydrate, snapshot cache, LRU texture và dấu hiệu Private Bytes tăng khi idle. Windows API EX2 lấy Private Working Set khi hỗ trợ và EX là fallback. Provenance ghi trạng thái nguồn ở lúc build.
- Lần thử đầu để phân pha chạm nhầm stub Sync V2 cho edition tối giản và lỗi compile do thiếu parent. Đã khôi phục stub và kiểm tra lại đường production có feature. Đừng đổi điều kiện `history-sync-v2` khi thêm hook.
- Hai lượt audit đầu của logger có bước check lỗi trước khi sửa test parser. API CI chỉ trả exit 1 cho audit và endpoint tải log chi tiết trả HTTP 403 từ Cloud. Dùng regression chạy cục bộ và đối chiếu audit sau bản sửa thay vì suy diễn thêm nguyên nhân.

### Bằng chứng RC.6 và bước tiếp theo

- Commit chức năng `42cd025f1f079c24fe92d792edf2a4c7058df75f` đã đạt 374 Lite, 432 Full, 6 TestKit trên Linux, test MSVC API riêng và TestKit cross-check. RustSec database `9af89d8` cho hai lockfile Windows x64 ghi 0 vulnerability với các cảnh báo dependency đã biết. [Audit tự động](https://github.com/huykhue-maker/ctdozlite/actions/runs/48832547917)
- A/B Xvfb của binary sạch có 8 lượt chưa đăng nhập. Median RSS bật log cao hơn 0,29 MiB, thêm một thread. CPU và startup ngắn dao động. [Baseline A/B](PERFORMANCE_BASELINE.md) · [Log tổng hợp mẫu](docs/lite/examples/NHEVIO_RUNTIME.md)
- Lượt Full đồng thời với chỉnh build provenance khiến rustdoc đọc nguồn mới với biến build cũ. Lượt chạy lại từ commit sạch đã qua đầy đủ. Lượt A/B đầu chạy đồng thời với Full cũng bị ghi đè binary. Script mới kiểm tra edition và hướng dẫn sao binary sang vị trí cố định.
- Việc chưa hoàn thành gồm codec và GPU thật, các chỉ số per-child, thời gian đợi lock SQLite, latency theo pha GUI và media theo phiên, calibration runtime overhead trên Windows, ổ đĩa đầy và multi-day. Hãy kiểm tra Standard hai lượt trên ASUS trước, tiếp theo thử phiên, lịch sử, Sleep/Wake, tray, file và cuộc gọi trên tài khoản thử. Mỗi lượt chỉ chia sẻ log hoặc AI_HANDOFF_ALL.zip đã xem lại.
- RC.6 tại `075f23d0ddc7751640438cc5c652862aaf799916` đã qua Windows CI với 393 test Lite và 9 test TestKit. Hai helper được khai báo ignored và được fixture tree gọi riêng. CI cũng xác minh H.264 software, checksum, đường dẫn Unicode và hai chặng hủy trong TestKit. [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48833757346)
- Daily ZIP có 26.111.072 byte, SHA-256 `940384379a74d0abfeaf904330c7ce2d259a4c32da9132f214570cb9375008ec`. [Nhevio-Windows-x64-Portable.zip](https://github.com/huykhue-maker/ctdozlite/actions/runs/48833757346/artifacts/16551467134)
- Developer TestKit ZIP có 32.952.760 byte, SHA-256 `d2cebc83c4b1eb24d93df1c297a633e0f5a7c59ef944c8936f20e59fb57294e4`. Hai artifact RC.6 này lưu tới 18/12/2026 (UTC). [Nhevio-Windows-x64-Developer-TestKit.zip](https://github.com/huykhue-maker/ctdozlite/actions/runs/48833757346/artifacts/16551661516)

### RC.7 — Phân loại thoát và khôi phục ghi nhật ký

- RC.6 đã có hai ZIP Windows xanh ở mục trước. Cloud thử tải artifact trực tiếp gặp HTTP 403. Digest của GitHub khớp SHA-256 do Windows runner tính sau khi xác minh manifest và giải nén.
- RC.7 phân biệt panic đã quan sát ở worker, lỗi trả về của GUI và panic thoát khỏi GUI. Sau lỗi flush, logger bỏ phần buffer còn lại và kiểm tra đuôi tệp sau khi mở lại. Regression dùng dữ liệu giả và `/dev/full` trên Linux để kiểm tra mã ENOSPC mà không lấp đầy ổ đĩa. [Schema](RUNTIME_LOG_SPEC.md)
- Workflow Windows xác minh opt-out bằng sáu tiến trình test riêng, mỗi tiến trình xử lý 2.048 lượt cập nhật và 64 span giả. Số đo của fixture không có renderer hoặc đăng nhập. [Windows workflow](.github/workflows/windows-lite.yml)
- Fixture Linux bật log phát hiện median chờ `finish` là 10,09 ms do sleep mỗi 10 ms. Đổi sang tín hiệu hoàn tất giảm median xuống 1,41 ms trong fixture, vẫn có giới hạn 500 ms khi I/O kẹt. [Số đo](PERFORMANCE_BASELINE.md)
- Checkout sạch `0597bd885148941b84be3035b9a4252880581868` qua 376 Lite, 434 Full và lượt A/B Linux được chạy riêng. Tám lượt GUI Xvfb xác minh tắt log, tự tạo log, ghi đủ terminal và median RSS chênh 0,28 MiB. [Bằng chứng đo](PERFORMANCE_BASELINE.md) · [Log mẫu RC.7](docs/lite/examples/NHEVIO_RUNTIME.md)
- Phần cứng và luồng dùng thật trên ASUS vẫn cần xác minh. Test ENOSPC của RC.7 dùng thiết bị thử Linux. [Audit RC.7](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718408) · [Windows CI RC.7](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425)
- Smoke GUI Xvfb trên cùng hồ sơ tổng hợp xác minh chuyển bản RC.6 → RC.7, ranh giới commit, ba phiên riêng, phát hiện ứng dụng bị kết thúc cưỡng bức và lần thoát sạch tiếp theo. Lượt bị kill không được gán nhãn crash đã xác nhận. RustSec kiểm tra cùng advisory database `9af89d8` ghi 0 vulnerability cho hai lockfile Windows x64, với các cảnh báo đã biết.

### RC.7 đã qua Windows CI

- Binary từ `0597bd885148941b84be3035b9a4252880581868`. Windows CI đạt 394 test Lite và 9 test TestKit. Lượt A/B được chạy riêng trong cùng workflow. Runner cũng xác minh H.264 software, checksum hai ZIP, hồ sơ Unicode, tự động bàn giao và hủy lượt TestKit. [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425)
- Daily ZIP 26.095.174 byte, SHA-256 `2dec64a679fad77ed6b03494db5b32c1f7d85c1c81bdb934d060d3e7a54620e9`. [Nhevio-Windows-x64-Portable.zip](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425/artifacts/16585112773)
- Developer TestKit ZIP 32.935.598 byte, SHA-256 `921b0476b9b7b0e6dad735b988f326b397dd0e7b7ebf7a404c8ef14968ee7a13`. Hai SHA-256 do runner ghi khớp digest GitHub. Artifact RC.7 còn hạn tới 19/12/2026 (UTC). [Nhevio-Windows-x64-Developer-TestKit.zip](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425/artifacts/16584854707)
- Mốc tiếp theo cần Standard A/B trên ASUS và dùng thật có kiểm soát để kiểm tra logged-in idle, Sleep/Wake và tài nguyên sau cuộc gọi. Giữ hồ sơ thật tại máy cá nhân. Xem trước file chia sẻ và ưu tiên Runtime Log hoặc AI_HANDOFF_ALL.zip. [Hướng dẫn chạy](docs/lite/RUN_LITE_WINDOWS.md)

## RC.8 — Daily driver

- Fetch xác nhận khởi đầu `a0131ee`. RC.7 ở mục trước là gói dự phòng. Không đổi định dạng vault hay SQLite trong checkpoint mạng.
- Mã mới dùng cooldown hoặc dừng mạng nền theo phản hồi của WebSocket, `lp_chat` và `lp_control`. Thế hệ credential được dùng chung trong clone và được thay khi đổi cookie hoặc logout. Từ chối được log theo mã cố định, giữ nội dung riêng tư ngoài log. [Schema](RUNTIME_LOG_SPEC.md)
- Đối chiếu upstream `751da28f`: hai commit sau baseline chủ yếu là ghi chú và beta updater/UI, chưa thấy bản vá transport tương ứng. PR zca-js #387 còn mở, mô tả hủy reconnect và bỏ callback cũ. Giải pháp RC.8 dùng primitives Tokio hiện có. Matrix Rust SDK (Apache-2.0), SQLite và OpenClaw (MIT) được xem ở mức nguồn tham khảo, không thêm mã/dependency từ các dự án. Cloud nhận HTTP 403 ở proxy khi truy cập trực tiếp hai trang chính thức Zalo. [Upstream](https://github.com/ctdoteam1110/ctdozlite/compare/57dea0ef...751da28f) · [zca-js #387](https://github.com/RFS-ADRENO/zca-js/pull/387) · [Matrix Rust SDK](https://github.com/matrix-org/matrix-rust-sdk) · [SQLite](https://github.com/sqlite/sqlite)
- Khi chỉnh fixture, lần compile đầu bắt được trường trạng thái đặt nhầm vào struct serialize và nhánh `else` lặp. Đã sửa để trạng thái chỉ tồn tại trong phiên in-memory và chỉ còn một nhánh backoff.
- Sync V2 ghi chunk tối đa 256 tin trong một giao dịch và kiểm tra kết quả hydrate trước khi ghi cache. Lỗi trên tin trùng ở câu UPDATE cũng được trả về để giao dịch rollback. Các chunk đã commit vẫn có thể đọc và xử lý lại theo nguyên tắc idempotent. Fixture kiểm tra rollback, tranh chấp writer, ghi lại và SQLite quick_check.
- A/B 2.048 tin tổng hợp trên Linux giảm median phần ghi từ 47,76 ms xuống 12,31 ms trong điều kiện fixture. WAL trước checkpoint từ 29.111.952 xuống 712.792 byte. [Baseline](PERFORMANCE_BASELINE.md)
- GitHub nhận push RC.8. Không có workflow chạy cho checkpoint mạng. Dispatch thủ công trả HTTP 422 với thông báo Actions bị tắt cho repository. Endpoint đọc cấu hình Actions trả HTTP 403 cho integration. Windows CI và audit của RC.7 ở trên vẫn xanh, hai artifact RC.7 chưa hết hạn.
- Thêm fixture loopback cho HTTP 403 có body chứa chữ “timed out” và POST hết thời gian sau khi máy chủ nhận request. GET phân loại bằng HTTP status có kiểu và POST form nhiều endpoint chọn duy nhất host ưu tiên. Cả hai fixture xác nhận host dự phòng không nhận request.
- Dispatch Audit CI cũng trả HTTP 422 vì Actions bị vô hiệu ở cấp repository, dù metadata workflow Windows riêng báo `active`. Build từ Cloud hiện có Rust MSVC target nhưng thiếu linker `lib.exe/link.exe`, Windows SDK và runner Windows. Gói RC.7 đã xác minh vẫn là bản tải dùng thử.
- Đọc thêm đường `RetryKind` của Matrix Rust SDK để đối chiếu việc tách lỗi tạm thời, lỗi vĩnh viễn và thời gian chờ do máy chủ trả. OpenClaw phân biệt lỗi trước/sau acknowledgement trong luồng retry chat. Kiến trúc và giấy phép được ghi để chọn tham khảo, còn fixture RC.8 kiểm tra trực tiếp hành vi Rust trong repo. [Matrix retry](https://github.com/matrix-org/matrix-rust-sdk/blob/main/crates/matrix-sdk/src/http_client/native.rs) · [OpenClaw retry](https://github.com/openclaw/openclaw/blob/main/src/gateway/server-methods/chat-send-retry.ts)
- Fixture cho biên transport và SQLite nằm dưới `tests/fixtures` và được gắn khi build test để dùng API private. Điều này giữ transport loopback trong test và không mở thêm endpoint kiểm thử trong binary phát hành.

### RC.8 bàn giao với Actions bị tắt

- Checkpoint RC.8 `3f61cc9` qua 384 Lite và 442 Full trên Linux. Các lượt riêng đã chạy fixture WAL, kiểm tra hàng đợi gửi và fallback HTTP theo kết quả đã ghi. TestKit qua 6 test Linux và `cargo check` cho MSVC target. RustSec target Windows x64 kiểm tra tại advisory DB `9af89d8` có 0 vulnerability, giữ các cảnh báo đã ghi.
- Smoke thực thi Linux từ RC.7 `0597bd8` qua RC.8 `c39b35a` giữ cùng hồ sơ tổng hợp và xác minh ba phiên riêng, ranh giới build cùng một lần kết thúc cưỡng bức rồi khởi động lại sạch. Kiểm tra này xác minh Runtime Log và chọn hồ sơ. DPAPI migration vẫn cần runner Windows.
- Đã xem ảnh login, hội thoại Dark và Cài đặt Light trên Xvfb với scale xấp xỉ 180%. Lượt preview đầu yêu cầu scene `login` không có trong harness. Lượt sửa chụp màn hình login từ Nhevio thực thi, dùng proxy loopback và không đăng nhập. Harness soak lần đầu đọc nhầm khóa texture và giả định tệp proc về children tồn tại. Lượt sửa dùng `texture_handles_released` và lấy PID con bằng `ps`. [Baseline](PERFORMANCE_BASELINE.md)
- RC.7 đã xác minh vẫn là gói Windows hiện có. Windows CI và Audit RC.8 đều bị chặn bởi cấu hình Actions ở cấp repository. Sau khi Actions hoạt động, dispatch `windows-lite.yml` và `independent-audit.yml` trên `lite/implementation`, đối chiếu `headSha`, hai ZIP trực tiếp và SHA-256 trước khi bàn giao RC.8. [Portable RC.7](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425/artifacts/16585112773) · [Developer TestKit RC.7](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425/artifacts/16584854707)

### Kiểm tra lại GitHub Actions cho RC.8

- Đã fetch và đối chiếu `lite/implementation` tại `d596669a916740ac7cf81431826ebc7acca08e0a`. GitHub báo hai workflow ở trạng thái `active` riêng lẻ, nhưng endpoint dispatch đều trả HTTP 422 `Actions has been disabled for this repository`. Endpoint quyền Actions của repository trả HTTP 403 `Resource not accessible by integration`.
- Nhánh mặc định `main` tại `57dea0efd3f2bb57c76c3e30a7179f9b5eb13ed7` chưa có hai workflow này. Push trên `lite/implementation` đủ điều kiện khởi chạy cả hai workflow khi Actions cấp repository được bật. Bản cập nhật `KNOWN_ISSUES.md` nằm ngoài `paths-ignore` của Windows CI và là lần thử push dành cho lần bàn giao này.
- Không có thay đổi mã ứng dụng hoặc quy trình build trong lần thử này. Chỉ xác nhận ZIP RC.8 sau khi có kết quả Windows runner, manifest gói và SHA-256 theo đúng commit.

### RC.8 trên ASUS Windows cục bộ ngày 12/12/2026

- Clone công khai và fetch xác nhận `origin/lite/implementation` tại `14be5e2c919381f93d558d7719889487deb7d79c`. Commit tooling cục bộ `8c49004` thêm [launcher Windows x64](scripts/build-nhevio-windows.ps1), dùng chung bước staging PE/DLL với workflow và giữ báo cáo TestKit headless trong evidence. Tám invariant repo và kiểm tra cú pháp PowerShell của launcher, script gói và bước staging đều đạt.
- ASUS Vivobook S16 S5606MA có Core Ultra 5 125H (14 nhân, 18 luồng), RAM 16 GB, NVMe Samsung 512 GB và Intel Arc driver `32.0.101.6127`. Windows 11 Home Single Language x64 báo build `26300.9974`, màn hình 3200 × 2000 tại 119 Hz và DPI 200%. Lúc kiểm tra đầu, C: còn 73,3 GiB, D: 43,6 GiB và RAM khả dụng khoảng 2,9 GiB. Dùng `-Jobs 1` khi build lần đầu.
- Rustup x64 đã cài sau khi xác minh SHA-256 từ nguồn chính thức. Các gói Rust `1.100.1` ban đầu gặp timeout. Đã hoàn tất Rust, MSVC v143, Windows SDK 26100 và CMake. [Preflight và launcher](docs/lite/RUN_LITE_WINDOWS.md#build-và-đóng-gói-cục-bộ) đã chạy thành công.
- Windows đã có phép đo đối chứng SQLite 2.048 tin tổng hợp ở lớp SQL. Median 57,617 → 6,545 ms và WAL 29.111.952 → 712.792 byte. Xem phương pháp, phạm vi và đường dẫn số liệu trong [baseline](PERFORMANCE_BASELINE.md#đối-chứng-sqlite-độc-lập-trên-asus-ngày-12122026).
- Hai artifact RC.7 phía trên vẫn có metadata và digest công khai, API tải ZIP ẩn danh trả HTTP 401. Sau khi có bản cục bộ đã xác minh, giữ riêng mỗi build và checksum trong thư mục `verified/` theo commit. Khôi phục bản cũ từ thư mục riêng và bản sao hồ sơ tương ứng dưới cùng người dùng Windows. [Cách quay lại bản trước](docs/lite/RUN_LITE_WINDOWS.md#cập-nhật-và-quay-lại-bản-trước)

## Bàn giao ASUS RC.9 ngày 12/12/2026

- Mốc phục hồi RC.8 `c1b1960198098f646b2ef0163f518f64c21ce2cd` đã được xác minh lại. Lỗi timeout Rust ở ghi chú tháng 12 phía trên đã được xử lý. Dùng Rust 1.100.1, MSVC 14.44.35207, SDK 10.0.26100.0 và cache có sẵn. Không ghi đè gói cũ. [Launcher](scripts/build-nhevio-windows.ps1) chạy offline với `-Jobs 1 -SmokeFfmpeg <đường dẫn FFmpeg>`.
- `1eca374` cache câu lệnh cho tin trùng. `d057f12` quản lý child media, thêm số liệu Runtime Log. `f0c211991b4924f4d105e432b3dbdedbff2ad273` là commit đóng gói RC.9. Không thay giao thức, app ID, DPAPI, schema SQLite, profile mặc định hoặc backend codec.
- RC.8 vượt qua 402 Lite và 9 TestKit. RC.9 vượt qua 403 Lite và 9 TestKit trên Windows x64. Kiểm tra gói gồm PE AMD64, DLL app-local, Unicode, lựa chọn hồ sơ phục hồi, FFmpeg tổng hợp, headless tự động, hủy trước chạy và sau khi kiểm tra gói. Hai ZIP mỗi mốc có cùng Nhevio.exe. RC.9 có EXE 55.222.272 byte, SHA-256 `66e43b26f83edeb30e69fa666031aba15707052b9e4aa4e42eee87c7afdc57b9`. Chữ ký số và FFmpeg không nằm trong gói.
- Dưới `D:\Nhevio-Development\dist\nhevio-local\`, giữ `c1b196019809-20261212T150100800Z\verified\` và `f0c211991b49-20261212T154234918Z\verified\`. Tệp `SHA256SUMS.txt` cùng cấp ZIP. Manifest từng tệp ở bên trong ZIP.

| Mốc | ZIP | SHA-256 |
| --- | --- | --- |
| RC.8 | Nhevio-Windows-x64-Portable.zip | `d87a04e7e3d51a560d8749412748c1db5a800db1726d18108fb2b53946306882` |
| RC.8 | Nhevio-Windows-x64-Developer-TestKit.zip | `a7db258ef5464626759312a7d70a2ae9b206032d55c252116c2aee77b2c6b218` |
| RC.9 | Nhevio-Windows-x64-Portable.zip | `b17d8841591eb961e27e4e8090bca72567d9e3e4f8ffb4b396e4f65522dbcb51` |
| RC.9 | Nhevio-Windows-x64-Developer-TestKit.zip | `5db67ae061f32b90f89fb701f35d1b34e96558cf52d8adfd0a071732c36cd0e3` |

[Kiểm toán và phương pháp](docs/lite/ASUS_RC9_AUDIT.md) · [Baseline](PERFORMANCE_BASELINE.md) · [Tồn tại](KNOWN_ISSUES.md). Bằng chứng thô trong `audit-asus-rc8-rc9/` chỉ giữ cục bộ. Để [quay lại](docs/lite/RUN_LITE_WINDOWS.md#cập-nhật-và-quay-lại-bản-trước), thoát hẳn RC.9, xác nhận đã dừng, giải nén Portable RC.8 vào thư mục khác và dùng bản sao dữ liệu trước cập nhật trên cùng máy và cùng tài khoản Windows. Giữ riêng dữ liệu phát sinh sau cập nhật. Không chép đè một DB đang mở.

### Kết luận đối chứng

Cả hai Standard đã hoàn tất, mỗi lượt 210 mẫu, 18 bước đạt, bỏ qua real_usage. Các tệp `RC8-standard/Reports/AI_HANDOFF_ALL.zip` và `RC9-standard/Reports/AI_HANDOFF_ALL.zip` trong thư mục audit có SHA-256 lần lượt `be52c5f639ea856179f4ea66cd5fb09ade523654c4b8223bc57f203c9dc4db11` và `50f2928f733ea721b51d8a0253f294876f98eda2fd95b7aac96d18d438da1208`. Xem `COMPARISON.json`, `IDLE_FOCUS.json`, `REPLAY_FINAL_AB.json`, `MEDIA_STOP_FINAL_AB.json`, `RUNTIME_WAL_AB.json`, `DPI.json` và `SYNTHETIC_RUNTIME.md` trong từng lượt Standard. Các tệp này chỉ có ở máy thử nghiệm.

Giữ RC.9 làm ứng viên thử nghiệm trên ASUS nhờ sửa lỗi hủy chuyển mã và giảm chi phí xử lý tin trùng. CPU toàn pha idle 0,1300% vượt mục tiêu, cần lặp với focus cố định và kiểm tra các đợt tải khi đổi focus. Chưa thay đổi chính sách mặc định. IME, Sleep/Wake, đăng nhập, đồng bộ, thiết bị thật và soak dài cần đợt có người tham gia. Không dùng hồ sơ cá nhân để tự động kiểm thử.

## Cài đặt Nhevio RC.9 theo người dùng

- Tiếp quản `e5ea122`, binary giữ nguyên `f0c211991b4924f4d105e432b3dbdedbff2ad273`. [ADR-0004](docs/adr/0004-nhevio-user-setup.md) và [hướng dẫn](docs/lite/INSTALL_WINDOWS.md). Build trên máy đang giữ ZIP bằng `pwsh -NoProfile -File .\scripts\build-nhevio-installer.ps1`. Không cần build Rust. Bản cài dùng hồ sơ riêng `%LOCALAPPDATA%\Nhevio\Data`. Portable, TestKit và các hash ASUS bên trên không đổi.
- Cloud không có ZIP Portable RC.9. Compiler Inno Setup 7.1.1 x64 dưới Wine 11 đã biên dịch cấu hình với EXE mẫu. Cài đường dẫn Unicode, cài lại, bật/tắt Startup và từ chối đổi thư mục khi nâng cấp hoạt động trên fixture. PowerShell 7.7.1 phân tích cú pháp và từ chối đầu vào sai SHA. Chưa có Setup RC.9 hoặc SHA-256 của Setup.
- Thử nghiệm thất bại cần lưu ý. Wine chỉ có x64 thiếu phần WoW64 khiến bộ cài compiler từ chối, dùng prefix thử nghiệm hỗ trợ x86 và x64. Không dựa vào PE FileVersion của ISCC (0.0.0.0), dùng `--version`. Còn phải kiểm thử đầy đủ manifest, gỡ, rollback và shell trên Windows với hồ sơ trống.

### Nghiệm thu bộ cài sau mốc `a1b577f`

- Đã thêm [kiểm thử PowerShell](tests/installer-input.ps1) và [kiểm thử Windows](tests/installer-windows.ps1). PowerShell 7.7.1 trên Linux qua 20 kiểm tra đầu vào, manifest cài đặt và cấu hình. Cả 8 invariant đạt. Đã sửa trường hợp biến `$archive` của caller làm che lỗi hash khi Dispose, thử riêng dấu phân cách ZIP kiểu Windows và chặn trùng lối tắt khi cài mới.
- Wine 11, Inno Setup 7.1.1 x64, EXE ví dụ của Inno, icon Nhevio và hồ sơ tổng hợp. Đã thử cài mặc định và đường dẫn tùy chọn Unicode, ghi nhận khóa gỡ HKCU, đọc trường WorkingDir/Arguments/Icon của Desktop, Start và Startup, bật/tắt Startup, chặn thư mục đã có tệp, chặn cài vào hồ sơ, đổi vị trí, trùng lối tắt. Gỡ thành công và giữ tệp log mẫu. Hai cấu hình số phiên bản giả lập cho phép nâng cấp, từ chối hạ tại chỗ (exit 7) và cài lại bản cũ sau khi gỡ. Không phải thử với binary ASUS hoặc DB thật. Trình đọc LNK tạm trên Linux cần loại ký tự NUL cuối trường của Wine.
- **Còn chờ Windows thật**. Chạy [lệnh đóng gói và nghiệm thu](docs/lite/INSTALL_WINDOWS.md#nghiệm-thu) trên ZIP ghim, kiểm tra metadata Windows, manifest sau cài, khóa EXE khi đang chạy, mở GUI và tạo Runtime Log từ lối tắt, Windows Search, Taskbar và rollback dữ liệu. Chỉ công bố hash Setup sau khi có tệp đã kiểm tra. Lưu ZIP nguồn và bằng chứng bên ngoài Git. Không dispatch lại Actions.

# Việc còn xác minh

<a name="setup"></a>
## Bộ cài Windows

- [Setup Preview](docs/lite/INSTALL_WINDOWS.md) đã có kiểm tra đầu vào và luồng xóa hồ sơ. Chưa có kết quả cài đặt RC.10 trên Windows thật. Cần kiểm tra chữ ký, shortcuts, nâng cấp từ RC.9, rollback và các ca xác nhận, liên kết, khóa, quyền, xóa dở. Không thử gỡ trên máy cá nhân.
- Giới hạn an toàn khi xóa gồm đường dẫn cục bộ dưới 260 ký tự, độ sâu tối đa 64 từ gốc ổ đĩa. Trình gỡ báo lỗi khi không thể xác minh. Không xóa kho ngoài Data hay bảo đảm xóa vật lý. Phải để bản sao và tệp xuất bên ngoài Data. Chưa kiểm tra các tình huống lỗi trên NTFS thật.

## RC.10 · Mốc đối chứng build Windows

Nền mã ứng dụng `6691f0b310858bafa7c4ab6c22e14cea235b516c` (rà soát độc lập), chưa có các cải tiến Runtime Log mới. Mốc đối chứng chỉ sửa tài liệu. Thử build native từ branch `lite/implementation` bằng [workflow Windows x64](.github/workflows/windows-lite.yml). Giữ SHA checkout trong biên bản, đối chiếu bản Portable và Developer TestKit với đúng lượt MSVC. Không dùng bản build đối chứng làm bằng chứng đã vượt qua các hồi quy Runtime Log ở mốc sau. Không phát hành ổn định hoặc chạy Setup trên hồ sơ RC.9.

## RC.10 · Sau rà soát độc lập

[Trạng thái bản Windows mới](docs/lite/RC10_PREVIEW_DELIVERY.md): đã bật lại Actions, kiểm tra đúng kết quả gắn với từng SHA. Giữ gói đối chứng tách biệt; kiểm chứng lại với đúng SHA bằng Codex Local.

Các sửa đổi được kiểm chứng bằng hồ sơ và dữ liệu thử; chưa chứng minh hành vi bộ chọn tệp, popup, khay, mic/camera hoặc đồng bộ trên Windows ở mốc mới. Phân biệt ca tự động với ca cần người và thiết bị được phép trong [quy trình Windows](docs/lite/RC10_LOCAL_ACCEPTANCE.md). RC.10 vẫn là Preview.

## RC.10 · Giới hạn bằng chứng Runtime Log

- Chỉ phát hiện tại các điểm đã liệt kê trong OBSERVABILITY_MAP.md. Không thể suy ra máy nhận đã đọc từ tin đến, hoặc dữ liệu đã lưu đủ chỉ vì số lượng bằng nhau. Cache cũ có thể đã ghi Read theo suy luận trước đây. Không tự sửa lịch sử thiếu bằng chứng.
- Cần thử lại trên Windows với thiết bị được phép dùng theo HANDOVER.md. Đặc biệt kiểm tra trạng thái gửi, popup khi đổi tài khoản, khởi động lại sau đồng bộ, hủy và nhập lại. Chưa nghiệm thu Android -1 và chưa tạo bản phát hành RC.10.
- Tệp có thể thiếu hàng do tranh chấp, đầy hàng đợi, đầy tệp hoặc lỗi lưu trữ. Bài đo Linux chỉ phản ánh chi phí gửi sự kiện cục bộ. Ghi log không xác nhận popup đã xuất hiện trên màn hình.

## RC.10 · Giao diện tối

Ảnh minh họa và fixture Linux không chứng minh độ khớp với từng phiên bản Zalo PC. Còn phải kiểm tra Windows, DPI, System theme và màu do người dùng đặt. Hình xem trước Dark trong Settings cũng đổi màu khi ứng dụng đang ở Light.

## RC.10 · Kết quả gửi và bản nháp

Cần thử [chuyển hội thoại khi gửi lỗi](docs/lite/FEATURE_COMPLETENESS.md) trên Windows. Nháp khôi phục khi đang ở hội thoại khác chỉ giữ văn bản trong RAM, chưa bảo đảm qua khởi động lại, không kèm tệp hay quan hệ trả lời. Không ghi đè nháp mới. Đã chặn ACK xóa nháp khi đích ở nền hoặc ô soạn đang bận. Còn phải thử Windows khi chuyển tài khoản và khi các lần ghi nháp SQLite hoàn tất đảo thứ tự. Không suy ra nhãn gửi sau khởi động từ ACK trên RAM.

Tìm kiếm đã nhảy theo ID lưu trữ. Tin ngoài trang có thể chưa có đủ tin liền kề, ảnh cùng album dùng chung khung tô sáng. Cần kiểm tra mở lại và tải thêm trên Windows. Cần đo chi phí truy vấn SQLite trong `workspace.rs` khi gõ. TestKit kiểm tra nháp chữ và tệp tổng hợp khi đổi hội thoại. Hàng tệp chỉ giữ trong RAM, dùng chung giới hạn 50. Nếu chuyển đích trước khi chuẩn bị xong, chọn lại tệp ở hội thoại gốc. Chưa xác minh hộp chọn tệp Windows và popup thật.

## RC.10 · Vị trí trong văn bản dài

Trước sửa, ca 100.000 đoạn tọa độ thiếu dấu đóng đôi khi vượt 500 ms trên Linux debug. Sau sửa đã đạt [kiểm tra lặp](docs/lite/FEATURE_COMPLETENESS.md). Windows cần chạy lại `location_map_integration`, thử đoạn lỗi ngay trước tọa độ hợp lệ và kiểm tra thao tác mở bản đồ. Chưa có số đo trên Windows.

## RC.10 · Tin đa phương tiện sau khi mở lại

[Fixture](docs/lite/FEATURE_COMPLETENESS.md) đã xác nhận các đường nạp và ghi trễ có thể làm hiện lại metadata. Đã chặn trong các ca thử với tin đi đã thu hồi, tin xóa và hết hạn. Chưa có bằng chứng Windows khi thiết bị kết nối lại, gói đến trễ hay mở hồ sơ cũ. Không có migration dọn dữ liệu ở các bản trước. Không suy ra xóa vật lý hay thay đổi cơ chế lưu tin đến.

## RC.10 · Thành viên nhóm

Đã sửa đường ghi đè tổng bằng kích thước danh sách. Trên [Windows Preview](docs/lite/RC10_WINDOWS_VALIDATION.md) tổng hiển thị khớp metadata ở các lượt đã quan sát nhưng danh sách nhóm lớn vẫn thiếu sau làm mới. Số ID giữ lại khớp số đã phân tích. Chưa đủ bằng chứng về dữ liệu đầu vào để thay đổi cách lấy danh sách. Trong cộng đồng giới hạn quyền xem, thành viên có thể chỉ thấy quản trị viên. Không tự kết luận quyền hay lỗi dịch vụ. Sau rà soát `f651a0b`, không dùng map hoặc mẫu để mở rộng danh sách tường minh. Cần kiểm tra lại dữ liệu cache cũ trước và sau lần làm mới hợp lệ. Snapshot cũ có tổng đúng bằng độ dài danh sách nhưng thiếu dấu xác minh có thể từng bị ghi đè. Hiển thị chưa rõ tổng tới khi có metadata tin cậy. Danh sách một phần không chứng minh đã tải đủ hồ sơ. Xem kịch bản ngắt mạng, làm mới, chuyển tài khoản và khởi động lại trong [ca nhóm](HANDOVER_HISTORY.md#rc10-evidence).

## RC.10 · Ảnh đại diện và ảnh tin nhắn

Đã tái hiện tải dư avatar ngoài vùng nhìn thấy và mất thumbnail trong hàng chờ bằng [fixture tổng hợp](docs/lite/FEATURE_COMPLETENESS.md). Đã sửa cục bộ. Vẫn cần đo khi cuộn nhanh trên Windows. Ảnh hỏng, HTTP 404/410 và avatar thiếu lần đầu là các vấn đề riêng.

Trong lần đăng nhập đầu ở 1542152, nhiều ảnh hiện chữ cái hoặc trạng thái đang tải. Thoát từ khay rồi mở lại cùng hồ sơ thì ảnh hiện. Chưa xác định nguyên nhân. Dùng bộ đếm cố định trong [Runtime Log](RUNTIME_LOG_SPEC.md) từ c4b14ee để so lần đăng nhập đầu và lần mở lại. Không gửi URL, ảnh hay dữ liệu phiên.

## RC.10 · Đồng bộ điện thoại

- [Windows local2](HANDOVER_HISTORY.md#local2) đã thấy tin cá nhân và nhóm sau V1 ở lượt thứ ba. Chưa chứng minh nguyên nhân thành công.
- Đã thấy tin sau khi mở lại có mạng. Ở c4b14ee, V2 không phản hồi. Lần đầu V1 hết hạn sau khoảng 180 giây, có thông báo gói ngoài lượt sau đó. Lần tiếp theo V1 nhập thành công. Chưa xác định nguyên nhân khác biệt. Còn phải thử mở ngoại tuyến, hủy rồi thử lại và kiểm tra trùng trên toàn bộ dữ liệu tổng hợp. Đã thấy một lỗi tải V1 và một lần hết thời gian khi điện thoại còn chuẩn bị. V2 chưa phản hồi trong các lượt này. Còn có trang bị giữ mốc, dù lỗi ngắt WebSocket ngay khi gặp trang không đọc được đã được sửa.
- Android `-1` chưa rõ nguyên nhân. Cần thiết bị thử được cấp quyền để kiểm tra thêm gói đến khi khởi động và khả năng lặp lại kết quả. Giữ nguyên yêu cầu xác nhận. Gói V1 không kèm mã theo lượt nên vẫn không thể phân biệt mọi bản phát lại cùng danh tính.
- Trang điều khiển hỏng hoặc thiếu tương quan có thể giữ con trỏ cho tới khi có trang hợp lệ. Khi V2 vượt giới hạn hoặc gặp lỗi sau khi đã ghi một phần, cần chạy lại đồng bộ. Không xóa SQLite. Không dùng số hội thoại GUI làm thước đo toàn bộ lịch sử.
- Clippy Full với `-D warnings` chưa đạt. Cần rà hai cảnh báo unsound của `lru 0.12.5` trong cây Full cùng các gói ngừng bảo trì hoặc đã bị rút. Không thay phiên bản phụ thuộc trong đợt sửa đồng bộ.
- Chưa phát hành RC.10. Sau khi nghiệm thu đầy đủ cần build cấu hình phát hành Windows x64 và xác minh lại SHA, ZIP và bộ cài. [Bằng chứng và giới hạn](RC10_SYNC_INVESTIGATION.md)

## RC.9 trên ASUS

- CPU idle toàn pha RC.9 là 0,1300%, cao hơn mục tiêu 0,1%. Khoảng nền ổn định cùng điều kiện có CPU tương đương RC.8. Cần lặp lại với focus cố định và đo các đợt CPU khi đổi focus. Mở lại phản hồi WM_NULL sau 345 ms so với 38 ms ở RC.8, cần lặp lại để đánh giá.

- Standard dùng hồ sơ tạm chưa đăng nhập. Còn chờ IME tiếng Việt, bố cục hẹp ở các DPI khác, màn hình phụ, Sleep/Wake, thao tác trực tiếp trên icon khay, khởi động lại Explorer, tài khoản thử nghiệm, QR, đồng bộ V1/V2, pin và chạy dài ngày. TestKit điều khiển cửa sổ sở hữu qua PID, HWND và stdin.
- Trên cửa sổ RC.9, `GetDpiForWindow` cho 192 DPI và egui ghi 200%. Cả hai probe Standard cho `primary_scale_percent=180`. Giữ nguyên nguồn đo, chưa kết luận nguyên nhân. Không dùng trường probe đó để suy ra scale từng cửa sổ hoặc độ mượt 120 fps.
- Các đường WS, lp_chat/lp_control và retry có fixture loopback. Chưa đo quota nhiều API đồng thời, mất mạng dài, tải sau đăng nhập, nhắn tin hoặc gọi thật. Không dùng session cá nhân. Fixture Windows xác minh DPAPI tổng hợp và nâng cấp plaintext. Chưa xác minh chuyển hồ sơ từ bản RC.7 thật.
- Dò máy ảnh khi cache lạnh có đoạn đồng bộ trên UI. Kênh lệnh worker chưa có giới hạn tổng. Cần đo queue, thời gian chờ Tokio và đường camera thực trên tài khoản thử nghiệm trước khi đổi hành vi. Chưa thử camera, microphone, audio hai chiều hoặc FFmpeg không chịu dừng ở mức driver.
- [Runtime Log](RUNTIME_LOG_SPEC.md) đã có số luồng, hãng adapter, backend GL và số child media. Chưa tách CPU/RAM từng child, GPU render thực tế, công suất, wakeup, context switch, VRAM, thời gian lock SQLite thuần hoặc riêng phần transform/ghi của Sync V2. Không suy diễn pin từ CPU. [Đối chứng codec](PERFORMANCE_BASELINE.md) chưa đủ cơ sở để thay backend hoặc profile.
- Windows MSVC và các regression Lite đã chạy cục bộ. GitHub Actions từng trả HTTP 422 ở `d596669`. Chưa có kết quả CI mới, RustSec mới, Clippy hoặc Full cho RC.9. [Bàn giao RC.9](HANDOVER_HISTORY.md) · [Kiểm toán](docs/lite/ASUS_RC9_AUDIT.md)
- Chưa thực hiện tra cứu nhãn hiệu bên ngoài dự án. Tên Nhevio chưa xuất hiện trong checkout trước mốc đổi tên.
- Artifact thử nghiệm chưa ký số. Giữ cơ chế bảo vệ mặc định của Windows.

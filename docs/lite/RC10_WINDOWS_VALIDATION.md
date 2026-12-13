# RC.10 Preview · Kiểm tra trên Windows ngày 13/12/2026

## Ứng viên

Checkout sạch `lite/implementation` tại `c4b14ee057baaaaa5f0593004999eb2c1465f413`, gồm hai commit cục bộ trên HEAD GitHub đã xác minh `1542152b9c30f016a507e2ce94a18edf2238f7a1`. Phiên bản `0.1.7-rc.10-preview.3`. Biên bản này chỉ áp dụng cho các tệp dưới đây. Không dùng kết quả của local2 hoặc Wine thay cho lần thử này.

| Tệp hoặc đầu vào | SHA-256 |
| --- | --- |
| `ctdozlite.exe` release và `App/Nhevio.exe` trong cả hai ZIP | `7cbda52a9659279ca59f5870e33c96a7859fa3b73f8282ba187005a1a2a57fd3` |
| `Nhevio-Windows-x64-Portable.zip` | `6417f730dd9ad01a4797ce1d7b4b2f36e7d0fe60633a5e8f3bb7aa6556bd5083` |
| `Nhevio-Windows-x64-Developer-TestKit.zip` | `dcc04527fa9e451373468d3c6bbc7fb5dad2a6fb682db5287bf9f497cd6f5912` |
| `Nhevio-Windows-x64-Setup.exe` | `27db5ed3e4496f6a648f96196665b0931413f3f2829ee20e7aa20734897c3f3e` |
| Manifest dự kiến khi cài | `28dddd9fc9c2b2285f849d6e89cf96680b770a3cf4e5c8812866d7dd3f1f04ec` |

## Hồi quy và đóng gói

Windows 11 x64, PowerShell 7.7.0 x64, Rust 1.100.1, MSVC 14.44.35207, SDK 10.0.26100.0. Chạy `scripts/build-nhevio-windows.ps1 -Jobs 4 -SmokeFfmpeg $ff` với Cargo ngoại tuyến, khóa dependency và FFmpeg cục bộ cho fixture. Build `x86_64-pc-windows-msvc` ở chế độ release với `--no-default-features --features lite`. Có cảnh báo Rust. Không chạy bộ Full.

- Đạt 35 kiểm tra đầu vào Setup, 8 quy tắc kho mã và kiểm tra cây dependency Lite. Lite đạt 474 ca, 0 lỗi. Chạy riêng cả 4 phép đo mặc định bỏ qua, đều đạt. Runtime Log A/B có 6 mẫu, phép đo nhóm ghi 128/128 sự kiện. Hai phép đo SQLite chạy với 2.048 dòng giả lập.
- TestKit đạt 9 ca, 2 ca phụ trợ bị bỏ qua. Đã thử gói giải nén ở đường dẫn Unicode, kiểm tra hồ sơ và đường dẫn khôi phục, chạy tự động với dữ liệu giả, H.264, hủy trước khi bắt đầu và sau bước xác minh gói. Chưa đo hiệu năng sử dụng thật.
- Ghim SHA-256 từ EXE đầu ra Rust và kết quả build sạch. Tính lại hash hai ZIP, kiểm tra danh sách tệp và từng hash với đầu vào và manifest, 18 dòng Portable và 24 dòng TestKit. Kiểm tra PE AMD64 GUI, phiên bản và DLL đi kèm.
- Chạy `scripts/build-nhevio-installer.ps1` với pin theo [hướng dẫn](INSTALL_WINDOWS.md), lần đầu dùng `-VerifyOnly`, lần sau dùng Inno Setup 7.1.1 x64 có chữ ký hợp lệ. Đối chiếu Setup 22.992.532 byte, PE AMD64 GUI, FileVersion `0.1.7.10003`, ProductVersion, `build.json`, hai nguồn ISS và SHA-256. Tính lại 17 dòng manifest từ App và hướng dẫn cài đặt, khớp metadata. Chưa kiểm tra cây tệp sau cài. Cả ứng dụng và Setup đều chưa ký số.
- Fixture `tests/installer-cleanup.iss` đạt 14 ca trong thư mục tạm. Không chạy Setup thật hoặc `tests/installer-windows.ps1 -DisposableProfile -LaunchGui` trên tài khoản cá nhân. Không có VM hay hồ sơ Windows dùng một lần thích hợp.

## Runtime Log trên hồ sơ tổng hợp

Chạy GUI release 7 lượt với `--gui --testkit-control --data-dir` trỏ đến thư mục thử riêng kết thúc bằng `.temporary-profile`. Đóng qua stdin riêng. Các cửa sổ phản hồi và thoát mã 0. Mặc định bật, tắt bằng cấu hình thử, thử riêng `--no-runtime-log` và `NHEVIO_RUNTIME_LOG=off`, sau đó bật lại. Hash tệp giữ nguyên cả ba lượt tắt, thay đổi khi bật lại. Một tệp log, hai cặp khởi động và đóng sạch, SHA và phiên bản khớp ở header và 28 hàng sự kiện. Kiểm tra một số chuỗi nhận dạng nhạy cảm trên fixture không thấy trùng. Hai tệp được điền sẵn đến gần giới hạn 1 MiB và 64 MiB đều có `LOG_LIMIT_REACHED` và không vượt trần.

## Kiểm tra thủ công trên Windows

### Lượt đầu với `1542152`

Bản release đầu có SHA-256 Portable `23f5340340c188c1e75a086a4c989b65a7cde2d89bbfae7a23befcc0073c6c8b`. Kiểm tra `--print-data-dir` trước khi mở bằng `--gui --data-dir` với hồ sơ mới. Không dùng hồ sơ cài đặt.

- Nhật ký đã lọc cho thấy đăng nhập thành công. V2 không có phản hồi, chuyển sang V1, ghi nhận chấp nhận yêu cầu, chờ chuẩn bị và nhận gói. `phone_sync` báo thành công, `sync_result` nhất quán, số hội thoại đã nạp bằng số có tin trong SQLite tại thời điểm đo. Có các lần ghi cache thành công. Số đếm không xác minh từng tin.
- Có `SYNC_CORRELATION_MISSING`, `SYNC_CURSOR_HELD` và bản ghi chẩn đoán bị bỏ. Không thấy `SYNC_PHONE_IMPORTED` trong lượt này. Chưa xác định nguyên nhân thiếu sự kiện. Không suy ra mất tin từ số bản ghi log bị bỏ.
- Một số lần `GROUP_ROSTER` là partial, có lần consistent. Các mẫu quan sát có tổng được báo và tổng hiển thị bằng nhau, kể cả khi chỉ tải được một phần ID. Cần phân biệt tổng nguồn, số ID đã nạp và mức đầy đủ của hồ sơ.
- Người thử xác nhận đã tải được tin, Android không hiện hộp xác nhận ở lượt này. Người thử báo giao diện và gửi nhận cơ bản hoạt động, tổng nhóm có vẻ đúng nhưng không nạp đủ danh sách. Chưa xác minh hoàn toàn tìm kiếm, lọc và từng tin mẫu.
- Ảnh chụp cho thấy nhãn vai trò sát tên, nút sát mép bị cắt, ảnh đại diện thay bằng chữ cái và có ảnh tin nhắn đang chờ tải. Trong cả 9 sự kiện danh sách nhóm quan sát được, số ID phân tích khớp số ID giữ lại và tổng hiển thị khớp tổng báo về. Sáu lượt có danh sách một phần. Chưa có bằng chứng cho trường phân trang hay quyền tải thêm. Không đổi giao thức.
- Quan sát tổng hợp trên hồ sơ thử cho thấy đa số hội thoại có địa chỉ ảnh đại diện nhưng cache có rất ít tệp avatar. Log của ứng viên này chưa phân biệt lỗi truyền, phản hồi HTTP và giải mã. Không suy luận tin trùng chỉ từ nội dung giống nhau ở hai thời điểm khác nhau.
- Sau khi tắt Runtime Log trong giao diện, thoát từ khay, mở lại cùng hồ sơ có mạng, bật lại công tắc và thoát, hash log suốt phiên tắt không đổi. Người thử xác nhận còn tin và ảnh hiện lại. Số tệp avatar trong cache tăng sau khi mở lại. Chưa kiểm tra ngoại tuyến, chưa xác nhận lưu chế độ Tối sau khởi động. Chưa xác định nguyên nhân thiếu ảnh lần đầu.

### Bản sửa `c4b14ee`

- `db3c881` tách vai trò khỏi tên, dành chỗ cho hai nút trên hàng thành viên và tính chiều rộng ba nút theo vùng khả dụng. Kiểm thử hình học egui ở 240, 276 và 340 DIP. `c4b14ee` bổ sung bộ đếm theo giai đoạn cho ảnh đại diện và ảnh thu nhỏ trong [Runtime Log](../../RUNTIME_LOG_SPEC.md). Không thay đổi yêu cầu mạng, xác thực hay cơ chế thử lại.
- Mở từ ZIP mới với cùng hồ sơ thử. Log ghi tiếp đúng SHA mới. Người thử xác nhận vai trò đã tách dòng và ảnh hiện. Danh sách thành viên vẫn thiếu sau khi làm mới. Hai lượt tải đầu tiên quan sát được đều có tổng hiển thị khớp tổng đã báo, chỉ phân tích được một phần ID. Không đủ bằng chứng để kết luận dịch vụ trả thiếu hay ứng dụng bỏ sót trường. Không tự bổ sung ID từ người gửi tin.
- Kỳ đo khi log bật lại ghi nhận 16 lượt avatar trúng cache và 7 lượt ảnh thu nhỏ (2 từ cache, 5 qua mạng). Cả hai loại đều có số lượt giải mã và chuyển sang bước đưa lên màn hình khớp số yêu cầu trong mẫu. Trong kỳ đầu, avatar chỉ đi qua cache.
- Lần đồng bộ lại đầu tiên **không đạt**. Thấy `SYNC_V2_NO_RESPONSE`, chuyển V1, `SYNC_V1_ACCEPTED`, `SYNC_CORRELATION_MISSING`, `SYNC_V1_PREPARATION_WAIT`, rồi `SYNC_V1_PREPARATION_TIMEOUT` sau khoảng 179,8 giây. Không thấy sự kiện nhận gói trước khi hết hạn. `phone_sync` thất bại, không thêm tin. `sync_coverage` một phần, số hội thoại trong bộ nhớ ít hơn số có tin trong SQLite. Hai phép đếm này chưa xác nhận mất dữ liệu. Không đủ điều kiện kết luận chống trùng khi nhập lại. Chưa thử hủy đồng bộ trên thiết bị.
- Không xác định được nguyên nhân hết hạn từ log. Không thay đổi tham số hay thời gian chờ. Lượt V1 thành công trước đó và lượt thất bại ở bản sửa dùng cùng mã đồng bộ, khác trạng thái hồ sơ. Không suy ra lỗi hồi quy chỉ từ hai lượt này.
- Khoảng 81,9 giây sau khi hết hạn có `SYNC_V1_PACKAGE_UNSCOPED` trước yêu cầu tiếp theo. Không có lượt V1 đang chờ tại thời điểm nhận thông báo, nên ứng dụng bỏ qua. Chưa đủ cơ sở quy gói đó cho một lượt cụ thể.
- Yêu cầu sau trên cùng EXE và hồ sơ lại chuyển từ V2 sang V1. Từ `SYNC_V1_PREPARATION_WAIT` đến `SYNC_V1_PACKAGE_RECEIVED` khoảng 81,3 giây. Lần này `phone_sync` thành công, `sync_result` và `sync_coverage` nhất quán. Quan sát thấy các lô dùng lại bản ghi. Có bản ghi chẩn đoán bị bỏ, chưa xác minh chống trùng toàn bộ. Vẫn giữ mở lỗi chờ gói không ổn định.
- Người thử xác nhận tin mẫu ở cả cá nhân và nhóm vẫn còn, mỗi tin chỉ xuất hiện một lần. Chưa kiểm chứng hủy trên thiết bị, tải lại ngoại tuyến hay tính duy nhất trên toàn bộ lịch sử.
- Sau khi mở thêm nhóm, tổng tích lũy của `image_stages.avatar` là 320 lượt yêu cầu và giải mã, 313 trúng cache, 7 qua mạng, 135 đến bước tải vào bộ nhớ đồ họa, 185 bị loại khỏi hàng chờ. Ảnh thu nhỏ có 4 lượt lỗi giải mã, 2 phản hồi 404 hoặc 410 và 2 lượt bị loại khỏi hàng chờ. Đây là số lượt, có thể gồm thử lại. Không gắn các lỗi với ảnh hoặc người cụ thể.
- `GroupMembersLoaded` có thể yêu cầu ảnh của cả danh sách. Hàng đợi tối đa 32 ảnh, xả tối đa 12 mỗi khung hình. Khi đầy, mã giải phóng khóa của mục cũ để có thể yêu cầu lại. Cần tái hiện bằng fixture cuộn nhóm lớn để phân biệt chờ tạm thời với ảnh bị kẹt. Chưa chứng minh đây là nguyên nhân thiếu ảnh khi đăng nhập lần đầu. Giữ nguyên giới hạn và hành vi tải.

## Phạm vi còn mở

Chỉ đánh dấu PASS cho hồi quy Lite trên Windows. Giữ 17 mục còn lại chưa đạt điều kiện phát hành. Tệp bằng chứng cục bộ dùng chung biên bản đã lọc cho 18 mục. Khi đối chiếu, dùng checkout sạch đúng SHA ứng viên ở trên.

- Thử cài thật và lối tắt, nâng cấp, quay lại RC.9 từ bản sao trước nâng cấp, migration và SQLite hai chiều bằng hồ sơ tổng hợp. Thử gỡ giữ dữ liệu, xóa có xác nhận và cơ chế bảo vệ trên NTFS theo [ma trận](../../PROJECT_SPEC.md#delivery). Dùng VM riêng.
- Hoàn thành các ca [chức năng](../../HANDOVER_HISTORY.md#rc10-evidence) chưa có quan sát, gồm mất mạng, hủy và thử lại, đổi tài khoản khi đang tải nhóm, DPI 100/125/150%, thông báo, đa phương tiện, gọi và xử lý lỗi. Xác minh thêm Runtime Log của bản đã cài. Không kết luận lỗi Android `-1` đã hết.
- Còn chờ rà soát bảo mật, dependency, giấy phép, hiệu năng thực tế, chữ ký, người duyệt độc lập và chủ dự án. Không phát hành chính thức Preview.

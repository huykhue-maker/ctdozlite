# Design system Nhevio

Biểu tượng là chữ N trong bong bóng thoại. Xanh ngọc đậm #124D4C và bạc hà #BAF2DF tạo nhận diện nền sáng/tối. File SVG là bản vector. ICO gồm 16, 20, 24, 32, 40, 48, 64, 96, 128 và 256 px. [Logo](src/assets/nhevio/logo.svg)

Typographic mặc định dùng Be Vietnam Pro đi kèm và font fallback Unicode hiện có. Dùng ngữ nghĩa palette của egui với bề mặt ứng dụng, sidebar, khung hội thoại, selection, input, nút chính, thông báo và metadata tin nhắn. Ưu tiên màu đủ tương phản, focus nhìn thấy được, padding theo bội 4 DIP và không dùng blur. Test ảnh bằng hồ sơ tổng hợp trước khi coi thay đổi bố cục đạt.

- Bề mặt sáng dùng trắng pha xanh và chữ xanh than. Bề mặt tối dùng xanh than, tên cuộc trò chuyện sáng và điểm nhấn bạc hà. Màu nút và chữ trên nút được tách riêng.
- QR và số điện thoại dùng điều khiển chọn tab của egui. Bố cục hai cột xuất hiện từ 760 DIP. Ở cửa sổ hẹp, logo và form xếp dọc trong vùng cuộn.
- Dùng palette cho sidebar, tìm kiếm, bong bóng, khung soạn tin, menu, popup cuộc gọi và Settings. Hội thoại có tiêu đề rõ và màn hình trống chỉ hướng dẫn bước tiếp theo.

RC.3 kiểm tra giao diện hội thoại, tệp đính kèm, xem ảnh, cuộc gọi, Cài đặt và thông báo trong ứng dụng bằng widget production ở chế độ xem trước. Dải Cài đặt hẹp giữ nhãn trợ năng và tooltip khi dùng icon. Nút gửi, badge chưa đọc và phóng ảnh sử dụng màu chữ của palette. Viền focus hỗ trợ điều hướng trên các nút được vẽ riêng.

Để tạo lại fixture giao diện, build `TestKitFixture` với `--no-default-features --features lite,testkit-ui-preview`. Chạy `TestKitFixture --preview-ui <thư-mục-mới-tuyệt-đối> <chat|attachment|image|call|settings|toast> <dark|light> [rộng] [cao]`. Fixture tạo thư mục mới và không khởi động worker phiên. Kiểm thử widget cuộc gọi không cần thiết bị nghe gọi. Thử toast và cơ chế thông báo desktop Windows trong các lượt riêng. ZIP chỉ có fixture benchmark `testkit-fixtures`.

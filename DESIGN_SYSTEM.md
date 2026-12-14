# Design system Nhevio

Biểu tượng là chữ N trong bong bóng thoại. Xanh ngọc đậm #124D4C và bạc hà #BAF2DF tạo nhận diện nền sáng/tối. File SVG là bản vector. ICO gồm 16, 20, 24, 32, 40, 48, 64, 96, 128 và 256 px. [Logo](src/assets/nhevio/logo.svg)

Typographic mặc định dùng Be Vietnam Pro đi kèm và font fallback Unicode hiện có. Dùng ngữ nghĩa palette của egui với bề mặt ứng dụng, sidebar, khung hội thoại, selection, input, nút chính, thông báo và metadata tin nhắn. Ưu tiên màu đủ tương phản, focus nhìn thấy được, padding theo bội 4 DIP và không dùng blur. Test ảnh bằng hồ sơ tổng hợp trước khi coi thay đổi bố cục đạt.

- Bề mặt sáng dùng trắng pha xanh và chữ xanh than. Bề mặt tối dùng xám than, tên cuộc trò chuyện sáng và điểm nhấn xanh dương. Màu nút và chữ trên nút được tách riêng.
- QR và số điện thoại dùng điều khiển chọn tab của egui. Bố cục hai cột xuất hiện từ 760 DIP. Ở cửa sổ hẹp, logo và form xếp dọc trong vùng cuộn.
- Dùng palette cho sidebar, tìm kiếm, bong bóng, khung soạn tin, menu, popup cuộc gọi và Settings. Hội thoại có tiêu đề rõ và màn hình trống chỉ hướng dẫn bước tiếp theo.

RC.3 kiểm tra giao diện hội thoại, tệp đính kèm, xem ảnh, cuộc gọi, Cài đặt và thông báo trong ứng dụng bằng widget production ở chế độ xem trước. Dải Cài đặt hẹp giữ nhãn trợ năng và tooltip khi dùng icon. Nút gửi, badge chưa đọc và phóng ảnh sử dụng màu chữ của palette. Viền focus hỗ trợ điều hướng trên các nút được vẽ riêng.

Để tạo lại fixture giao diện, build `TestKitFixture` với `--no-default-features --features lite,testkit-ui-preview`. Chạy `TestKitFixture --preview-ui <thư-mục-mới-tuyệt-đối> <chat|attachment|image|call|settings|toast|cards|search|missing-photo> <dark|light> [rộng] [cao]`. Fixture tạo thư mục mới và không khởi động worker phiên. Cảnh `missing-photo` dùng tin ảnh giả thiếu cả URL và thumbnail, không giả lập lỗi tải qua mạng. Kiểm thử widget cuộc gọi không cần thiết bị nghe gọi. Thử toast và cơ chế thông báo desktop Windows trong các lượt riêng. ZIP chỉ có fixture benchmark `testkit-fixtures`.

## RC.10 · Dark Mode

Nguồn màu là [ảnh giới thiệu Dark Mode của Zalo PC trong bản phân phối công khai](https://github.com/kenshichi/ZaloPC4Linux/blob/HEAD/pc-dist/assets/inapp-welcome-screen-06-darkmode.336078e876ae12bf42474586745397f0.png), Git blob `b22420e02951b386387dbb1b3f900ef3150609ce`. Ảnh minh họa tính năng qua kho bên thứ ba, chưa xác minh bằng ảnh chụp trực tiếp từ Windows của nhà phát hành. [Ảnh giao diện song song](https://github.com/nguyendaihoanh/zalo-pc-oa-switcher/blob/main/docs/screenshots/song-song.png) là bản dựng HTML, chỉ tham khảo cách phân lớp. Không đưa tài sản của bên thứ ba vào ứng dụng.

| Vùng | Mẫu sRGB trên ảnh 1826 × 1326, gốc trái trên |
| --- | --- |
| Thanh dọc và nền chat | #14161A tại (204,620) và (1160,448) |
| Danh sách | #1B1E23 tại (461,851) |
| Tin nhận | #282D33 tại (951,880) |
| Tin gửi | #1F344D tại (1456,1027) |

Những màu khác là lựa chọn xấp xỉ cho Nhevio. Ví dụ vùng chọn #233F62, hover #32363D, ô nhập #202328, hộp thoại #25282E, viền #424850, chữ #EDF0F5, điểm nhấn #79B6FF. Áp dụng trong ThemePalette::dark cho Lite và Full. Light và các tùy chỉnh vẫn qua đường xử lý hiện hành. Kiểm thử fixture yêu cầu tương phản ít nhất 4,5:1 cho các cặp chữ và nền được kiểm tra.

## RC.10 Preview · tiêu chí tương tác

Đây là **mục tiêu nghiệm thu**, không phải kết quả đo. Xem [cơ sở, đường mã và ca đối chứng](docs/lite/UX_HCI_REVIEW.md). Giữ nhận diện, cài đặt và phím gửi hiện có. Ưu tiên đúng người nhận và giữ nháp hơn hiệu ứng.

- **Đọc và bấm:** kiểm tra Light/Dark ở 1080 × 700 và 720 × 560 điểm, trên Windows thêm DPI 100/125/150%. Tên dài không che giờ hoặc số chưa đọc. Dấu trên và dưới chữ tiếng Việt không bị cắt. Chữ thường ≥ 4,5:1 so với nền thực, dấu hiệu cần để nhận biết nút và focus ≥ 3:1 so với vùng liền kề. Kiểm tra riêng từng trạng thái, không suy từ một cặp màu. Ưu tiên vùng bấm ≥ 24 × 24 điểm egui cho nút độc lập, không cần phóng to hình vẽ. Ghi rõ ngoại lệ và kiểm tra không bấm nhầm nút bên cạnh.
- **Bàn phím:** Tab và Shift+Tab đi đúng thứ tự, luôn thấy ô hoặc nút đang nhận phím, kể cả thanh hẹp. Mỗi lần kích hoạt chỉ đổi trạng thái một lần. Esc đóng lớp trên cùng, không xóa nháp phía dưới. Khi đóng lớp phủ, trả focus về nơi mở nếu còn hợp lệ. Không chỉ dựa vào màu, rê chuột hay hiệu ứng để diễn đạt trạng thái.
- **Chuyển động:** phản hồi tại chỗ trước khi chờ tác vụ nền. Dùng thời gian thực của egui, giữ chuyển tiếp ngắn và cho phép đảo chiều. Khi tắt hiệu ứng, giá trị phải đạt đích ở lần cập nhật đầu, kể cả giữa chuyển tiếp. Không tự vẽ liên tục khi đứng yên. Không đổi vị trí tin đang đọc khi ảnh hoặc lịch sử phía trên tải xong. Nếu đang bám cuối, giữ cuối, trừ lúc nhảy tới tin cụ thể.
- **Đo riêng:** mục tiêu p95 từ thao tác đến phản hồi nhìn thấy < 100 ms. Một chu kỳ màn hình 60/120 Hz dài khoảng 16,67/8,33 ms. Thời gian xử lý trong ứng dụng chỉ là một phần của chu kỳ, không chứng minh tốc độ trình chiếu. Ảnh tĩnh không xác minh chuyển động, tốc độ, focus qua nhiều bước hay thông báo Windows.

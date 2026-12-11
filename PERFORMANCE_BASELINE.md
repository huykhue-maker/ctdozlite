# Baseline hiệu năng Windows

| Chỉ số | Phase 4 đã đối chiếu CSV | TestKit 2.0 đã đối chiếu CSV |
| --- | ---: | ---: |
| Private Bytes median idle | 81,48 MiB | 76,62 MiB |
| Private Working Set idle | 51,07 MiB | 45,23 MiB |
| CPU idle toàn máy | 0,3685% | khoảng 0,0176% |
| CPU thu nhỏ | Không dùng Real Usage để đối chiếu idle | khoảng 0,0036% |
| CPU ở khay | Chưa có ca vào khay đủ điều kiện | khoảng 0,0127% |
| Cửa sổ đầu tiên | 38–108 ms ở các lượt mở thành công | khoảng 37 ms |
| Thoát có kiểm soát | Ba timeout trong Full và Comparison | hai lần thành công |

Bảy ZIP Phase 4 ghi TestKit 1.0.0 và tổng cộng 892 mẫu. ZIP TestKit 2.0.0 chế độ Deep có 712 hàng CSV. SHA-256 EXE `ce3f2cda…f55179` khớp bản build tại `8800868`. Pha idle có 45 mẫu đủ bộ nhớ, 44 khoảng CPU trên 88,692 giây. CPU trung bình tính theo thời gian từng khoảng. Lần mở đầu phản hồi thông điệp cửa sổ sau 552 ms. [Dữ liệu Phase 4](docs/lite/phase-5-6.md) · [Build của mẫu Deep](https://github.com/huykhue-maker/ctdozlite/actions/runs/48800245196)

Pha Deep dùng hồ sơ tạm. Lượt fixture có 512 hội thoại tổng hợp, 46.336 lượt render, nhả texture handle và dừng worker. Median Private Bytes của fixture là 111,75 MiB trong pha media và 69,00 MiB sau pha media. FFmpeg app-local, cuộc gọi thật và lượt đăng nhập được bỏ qua. Kết quả chỉ làm mốc cho lần đo tương đương. Giữ riêng Private Working Set, Working Set, Private Bytes và scope thực thi.

Đo Standard trên cùng máy và cùng điều kiện nguồn/màn hình trước khi chọn tối ưu. Với RAM sau đăng nhập, dùng tài khoản thử nghiệm và giữ từng giai đoạn logged-in idle, post-media idle và post-call idle đủ dài. Mốc cửa sổ đầu tiên không xác minh trạng thái tương tác hay sẵn sàng sau đăng nhập.

## Thay đổi có thể đếm được trong RC

- Màn hình chưa đăng nhập bỏ sáu lần giải mã PNG và sáu lần tạo texture phản ứng. Sáu ảnh 48 × 48 tương đương 55.296 byte pixel RGBA trước chi phí cấp phát/driver. Workspace vẫn nạp chúng ở lần render đầu tiên sau đăng nhập.
- Làm mới nháp và nhắc việc dùng lại một kết nối SQLite. Trước đây thao tác mở cùng tệp hai lần để đọc danh sách và nội dung nháp.
- Các số đếm trên đến từ đường mã và kích thước tài nguyên. Cần đo Windows thực tế để biết chênh lệch RAM, CPU và độ trễ.

## Profile trong RC

Balanced mặc định giữ ngân sách texture 24 MiB khi hệ thống không báo áp lực cao. Eco dùng 12 MiB và bỏ chuyển động trang trí. Khi Windows báo tải bộ nhớ từ 90%, ngân sách texture giảm về mức 8 MiB vốn đã dùng cho idle. Texture đang hiển thị được bảo vệ theo chính sách cache hiện có. Performance rút thời gian chuyển động khi xác nhận có nguồn AC và vẫn dùng ngân sách Balanced. Số lõi logic, RAM và nguồn điện lấy từ cơ chế hệ thống tại khởi động, khi lấy lại focus hoặc đổi profile. Không thay power plan, affinity, chu kỳ mạng hay codec mặc định. GPU, topology, refresh và capability codec vẫn đo riêng bằng TestKit. Các profile cần chạy A/B trên ASUS.

## RC.4 và phép đo tiếp theo

- Audit giữ nguyên hai lockfile. Wasmtime được khởi tạo khi dùng Sync V2. Lượt đồng bộ giữ cache module qua các batch đang xử lý và giải phóng khi đợt đồng bộ đã xong. Renderer tiếp tục dùng giới hạn texture, có bảo vệ ảnh đang hiển thị.
- Lịch sử nền bảo toàn read-point và thiết lập tin tự xóa trong SQLite trước khi làm mới cache. Worker kiểm tra thế hệ tài khoản và chỉ xuất snapshot cache khi lần ghi DB thành công.
- Build Windows trước đây đo 55.773.696 B cho Thin LTO, 52.928.512 B cho Fat LTO và 45.869.568 B với opt-level s. Giữ mặc định vì ba lượt mới chỉ đo dung lượng EXE. Khi so lại, đo Standard, độ trễ mở lịch sử và tải media cùng nguồn điện, màn hình, hồ sơ và FFmpeg rồi mới đổi mặc định. [Cấu hình build](.github/workflows/windows-lite.yml)
- Microbenchmark Linux debug, 50.000 gói RTCP tổng hợp giống nhau. Đường tạo mô tả mất 93,1 ms và đường chỉ nhận diện phản hồi mất 8,1 ms trong lượt ghi nhận. Regression đối chiếu PLI, FIR, compound packet và dữ liệu ngắn. Đây là chi phí bộ phân tích tại chỗ. Cần đo đường media thật trước khi kết luận về CPU toàn ứng dụng.

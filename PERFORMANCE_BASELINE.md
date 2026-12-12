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

## Nhật ký runtime RC.6

Đối chứng tại `42cd025f1f079c24fe92d792edf2a4c7058df75f` dùng cùng một binary debug Lite Linux được sao chép cố định, Xvfb 1280 × 900, tám hồ sơ tổng hợp chưa đăng nhập và proxy loopback. Chạy luân phiên bốn lượt bật và bốn lượt tắt bằng `--no-runtime-log`. Mỗi lượt đợi cửa sổ, ổn định hai giây rồi đo tám giây. Mốc startup lấy từ lần đầu nhìn thấy cửa sổ trong X11, polling khoảng 40 ms. Mốc shutdown gồm độ trễ thao tác XTest và chờ exit.

| Chỉ số median | Tắt | Bật |
| --- | ---: | ---: |
| RSS ở cuối idle | 136,28 MiB | 136,57 MiB |
| Thread count | 16 | 17 |
| CPU time trong cửa sổ 8 giây | 105 ms | 95 ms |
| Startup tới cửa sổ | 90 ms | 136 ms |
| Gửi phím thoát tới exit | 490 ms | 488 ms |
| Process write bytes trong riêng cửa sổ idle | 0 | 0 |
| File runtime sau khởi động và thoát | 0 byte | 8.874 byte |

Mức chênh RSS quan sát được là 0,29 MiB. Mẫu nhỏ và startup dao động, nên chưa quy mức chênh khởi động hoặc CPU cho riêng logger. I/O không có write trong cửa sổ idle tám giây, ngoài các batch khi mở và thoát. Thử nghiệm không đo wakeups, frame pacing của compositor, logged-in workload, power hoặc mức overhead trên Windows. TestKit Standard trên ASUS cho phép chạy hai lượt với mặc định và `NHEVIO_RUNTIME_LOG=off`. [Log mẫu RC.6 từ hồ sơ tổng hợp](https://github.com/huykhue-maker/ctdozlite/blob/075f23d0ddc7751640438cc5c652862aaf799916/docs/lite/examples/NHEVIO_RUNTIME.md)

Tái tạo đối chứng trên Linux dev với Xvfb, X11/XTest và `xwininfo` đã cài.

```bash
cargo build --locked --no-default-features --features lite --bin ctdozlite
binary_dir=$(mktemp -d)
install -m 700 target/debug/ctdozlite "$binary_dir/Nhevio"
xvfb-run -a -s '-screen 0 1280x900x24' python3 scripts/benchmark-runtime-log-linux.py "$binary_dir/Nhevio" "$binary_dir/evidence"
```

Lần thử song song với Full đã hết thời gian chờ cửa sổ Nhevio vì Cargo Full ghi đè `target/debug/ctdozlite`. Lượt trên giữ bản sao binary ngoài `target` và kiểm tra `--version` trước khi đo.

## Thời gian flush Runtime Log RC.7

Fixture logger trong tiến trình test riêng gửi 2.048 cập nhật bộ đếm và 64 span tổng hợp. Lượt Linux bật log có median thời gian chờ sau workload là 10,09 ms với vòng chờ cũ và 1,41 ms khi nhận tín hiệu từ writer. Mỗi cấu hình có ba mẫu, thời gian này chỉ đo lần gọi `finish`. Median thời gian gọi producer bật log lần lượt là 156 và 158 µs cho toàn bộ lượt. Số đo gồm lập lịch của tiến trình test và I/O của hệ thống runner. Các số đo này chưa đại diện cho GUI hoặc hiệu năng máy thật.


Đối chứng GUI Xvfb cho `0597bd885148941b84be3035b9a4252880581868` lặp phương pháp RC.6 trên binary mới. Median RSS tắt/bật là 136,31/136,59 MiB, thread count 16/17, startup 87/89 ms và CPU tiến trình 55/65 ms trong cửa sổ idle 8 giây. Sáu lượt báo cáo fixture headless Windows được ghi độc lập trong CI. [Mẫu RC.7](docs/lite/examples/NHEVIO_RUNTIME.md)

Windows x64 RC.7 ghi ba lượt tắt và ba lượt bật log trên cùng chương trình test headless. Mỗi lượt gửi 2.048 cập nhật bộ đếm và 64 span. Median chi phí đoạn producer tắt/bật là 49/261 µs, chờ `finish` là 0/5,524 ms và mức tăng Private Bytes của tiến trình test là 0/108 KiB. Median file log khi bật là 25.743 byte. Các mẫu Windows nằm trong job annotations. [Windows CI](https://github.com/huykhue-maker/ctdozlite/actions/runs/48902718425)

## RC.8 — Ghi trang Sync V2 theo giao dịch

Fixture SQLite trên Linux ghi 2.048 tin tổng hợp vào tệp mới. Cả hai biến thể dùng cùng câu lệnh insert đã cache. Ba lượt mỗi biến thể, tắt auto-checkpoint trong fixture để đọc kích thước WAL ngay sau phần ghi.

| Median | Autocommit mỗi tin | 256 tin mỗi transaction |
| --- | ---: | ---: |
| Thời gian phần ghi | 47,76 ms | 12,31 ms |
| Dung lượng tệp WAL trước checkpoint | 29.111.952 byte | 712.792 byte |

Mức chênh trên fixture phản ánh thời gian ghi và kích thước WAL, chưa đo I/O vật lý, pin hay hiệu năng trên ASUS. Cấu hình WAL và auto-checkpoint của ứng dụng giữ nguyên. [Fixture](src/store.rs)

Fixture giao diện Linux Xvfb 35 giây đi qua 512 hội thoại với ba tập 1.000/10.000/50.000 tin và 1.178 frame. SQLite quick_check, worker join và nhả texture handle đều đạt. Quan sát từ ngoài mỗi khoảng 250 ms ghi 146 mẫu. Sau setup, fixture giữ 14 luồng, 13 file descriptor và không có tiến trình con quan sát được. Peak RSS 133,16 MiB, hai chặng cuối giữ 129,64 MiB trong các mẫu thu được. Đây là fixture tăng tốc trên Linux, chưa xác minh giải phóng bộ nhớ driver GPU, handle Windows hay thiết bị gọi.

### Đối chứng SQLite độc lập trên ASUS ngày 12/12/2026

Windows 11 Home Single Language x64 build 26300.9974, Core Ultra 5 125H (14 nhân, 18 luồng) và NVMe Samsung 512 GB. Phép đo dùng Python 3.15.2 x64 với SQLite 3.53.4. Lấy schema bảng, index, cột snapshot và câu INSERT từ `src/store.rs` tại `8c49004`. Dùng 2.048 tin tổng hợp theo fixture RC.8, một DB mới mỗi lượt, WAL, `synchronous=NORMAL`, `wal_autocheckpoint=0` và cùng câu lệnh đã cache ở cả hai biến thể. Mỗi biến thể có ba lượt xen kẽ. Mỗi DB đạt đủ 2.048 hàng và `PRAGMA quick_check(1)` trả `ok`.

| Median | Autocommit mỗi tin | 256 tin mỗi transaction |
| --- | ---: | ---: |
| Thời gian ghi | 57,617 ms | 6,545 ms |
| WAL trước checkpoint | 29.111.952 byte | 712.792 byte |

Tệp cục bộ `dist/nhevio-local/sqlite-cpython-20261212T135731410851Z/SQLITE_AB.json` lưu cả sáu mẫu. Phép đo có phạm vi SQLite qua CPython. Baseline Windows của binary RC.8, Runtime Log và TestKit Standard vẫn cần chạy. [Fixture Rust để đối chiếu](tests/fixtures/rc8_sqlite_batch.rs)

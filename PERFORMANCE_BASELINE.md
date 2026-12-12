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

Tệp cục bộ `dist/nhevio-local/sqlite-cpython-20261212T135731410851Z/SQLITE_AB.json` lưu cả sáu mẫu. Phép đo có phạm vi SQLite qua CPython. Kết quả Windows với Rust và Standard được ghi ở phần tiếp theo. [Fixture Rust để đối chiếu](tests/fixtures/rc8_sqlite_batch.rs)

## Standard và đối chứng RC.8 → RC.9 trên ASUS

[Kiểm toán cục bộ](docs/lite/ASUS_RC9_AUDIT.md) ghi phạm vi, nguồn và giới hạn. Gốc số liệu là `dist/nhevio-local/audit-asus-rc8-rc9/`. Hai lượt Standard dùng cùng trình chạy thử, Balanced mặc định, bật Runtime Log, hồ sơ tổng hợp riêng, nguồn AC và FFmpeg 9.1 app-local. Chỉ số bộ nhớ là median của các mẫu đủ tiến trình. CPU là trung bình có trọng số theo thời gian, quy về 18 luồng logic của máy. Không dùng tổng trung bình của các pha khác nhau.

Mỗi lượt có 210 hàng, 0 khoảng trễ theo ngưỡng TestKit, 18 bước đạt và chỉ bỏ qua real_usage. Phần cứng ASUS S5606MA, iGPU Intel Arc driver 32.0.101.6127, Core Ultra 5 125H, 16 GB, Windows 11 build 26300. Màn hình 3200 × 2000 ở 120 Hz theo EnumDisplaySettingsW. Hai probe báo scale 180%, còn GetDpiForWindow trên HWND RC.9 trả 192 DPI, GetScaleFactorForMonitor từ probe độc lập trả 200% và cả hai callback egui ghi 200%. Không thay đổi cấu hình màn hình. Cả hai lượt có nguồn AC, pin 79%. Probe không xác định power plan. Kiểm tra GUID ngoài lượt chạy khớp Windows Balanced. Lúc bắt đầu còn 2,26 và 3,37 GiB RAM khả dụng.

| Chỉ số | RC.8 c1b1960 | RC.9 f0c2119 |
| --- | ---: | ---: |
| Mở đầu, cửa sổ / phản hồi WM_NULL (ms) | 37 / 606 | 37 / 594 |
| Mở lại, cửa sổ / phản hồi WM_NULL (ms) | 36 / 38 | 37 / 345 |
| APPLICATION_READY từ lúc khởi tạo logger, đầu / lại (ms) | 498 / 260 | 519 / 266 |
| Idle, số mẫu bộ nhớ / số khoảng CPU | 45 / 44 | 45 / 44 |
| Idle, thời gian CPU quan sát (s) | 88,757 | 88,822 |
| CPU idle toàn pha | 0,05281% | 0,12998% |
| CPU mất focus ổn định, 21 khoảng | 0,01229% | 0,01228% |
| CPU thu nhỏ / khay | 0,01794% / 0,01519% | 0,01434% / 0,00505% |
| Private Bytes idle (MiB) | 77,22 | 70,32 |
| Working Set idle (MiB) | 125,86 | 122,17 |
| Private Working Set idle (MiB) | 49,32 | 45,55 |
| Private Working Set thu nhỏ / khay (MiB) | 52,02 / 52,05 | 55,74 / 55,86 |
| Thread / handle idle, median TestKit | 19 / 345 | 19 / 345 |
| Thread / handle khay, median TestKit | 13 / 340 | 13 / 340 |
| EXE (byte) | 54.968.320 | 55.222.272 |
| Fixture egui, số callback | 9.362 | 9.238 |
| Fixture media / sau media, Private Bytes (MiB) | 111,26 / 67,90 | 110,82 / 67,71 |

RC.9 vượt mục tiêu CPU idle 0,1% ở toàn pha. TestKit giữ nhãn idle kể cả lúc đổi focus. Lượt RC.8 có một lần mất focus trong pha, RC.9 có hai lần mất và một lần lấy lại. Ba khoảng tốn CPU nhất của RC.9 kết thúc ở giây 39,55, 41,57 và 51,66 quanh các chuyển trạng thái. Không xác định được nguyên nhân từ tương quan này. Phân tích bổ sung sau khi xem sự kiện chọn cùng cửa sổ từ giây 60 đến trước 105 của phiên mở lại, chỉ lấy khoảng nằm trọn bên trong và không có chuyển focus hay minimize. Mỗi bản dùng 0,09375 giây CPU trên 42,363 và 42,407 giây. Xem `IDLE_FOCUS.json`. Không thay số toàn pha bằng số của đoạn con.

Mỗi bản chỉ có một Standard. Khác biệt tải máy, focus và thời điểm WM_NULL có thể ảnh hưởng kết quả. Chưa đủ căn cứ nói RC.9 tiết kiệm RAM/CPU desktop hoặc mở nhanh hơn. Cả hai phiên mỗi bản có SETTINGS_QUEUE_DRAINED và SHUTDOWN_COMPLETE, exit code 0 và Job Object rỗng. Cả hai fixture 512 hội thoại đều qua quick_check, peak 27 image texture, nhả handle và join worker. Không kết luận về rò VRAM hay thời gian frame hiển thị từ các số này.

### Runtime Log và SQLite WAL

- `RUNTIME_WAL_AB.json` đo binary test của mỗi mốc theo thứ tự ABBA hai lần khi không biên dịch. Mỗi tổ hợp có 12 mẫu. Fixture logger không có renderer, 2.048 cập nhật và 64 span. Khi tắt, median producer đều 19 µs và file 0 byte. Khi bật, producer 123,5 → 127,5 µs, khởi tạo 118 → 129 µs, chờ kết thúc 11,527 → 11,575 ms, Private Bytes tăng 132 → 138 KiB, file median 23.265,5 → 24.278 byte. Độ phân giải CPU chưa đủ để tách chi phí này. Không kết luận về wakeup hoặc điện.
- Log desktop tổng hợp hai phiên ghi 19.260 → 20.974 byte, không có queue drop. RC.9 có 5 mẫu thread hợp lệ, 0 child media ở màn hình chưa đăng nhập, vendor intel và glow_opengl 3.3. Cận bucket 2 ms chứa 124/128 và 363/365 callback của ứng dụng. Mỗi bản có một callback trên 16 ms. Số callback khác nhau, không có timestamp trình bày từ compositor.
- Phép ghi 2.048 tin mới chia lô 256, WAL auto-checkpoint tắt trong fixture, cho median 12,501 → 12,159 ms, WAL 712.792 byte ở cả hai. Autocommit đối chứng 82,275 → 81,897 ms, WAL 29.111.952 byte mỗi bản. Việc gộp giao dịch đã có ở RC.8. Không ghi nhận cải thiện write amplification từ thay đổi RC.9.

### Đối chứng chức năng và hiệu năng

- Phép đối chứng trong `REPLAY_FINAL_AB.json` chạy hai binary test Lite MSVC debug liên tiếp theo thứ tự ABBA lặp 3 lần. Mỗi lần tạo một `MessageStore` SQLite trong RAM, chèn 2.048 hàng rồi phát lại 5 lần cùng dữ liệu. So sánh đủ số hàng và nội dung. Không có wal hoặc I/O đĩa trong phép đo này. Đối chứng RC.8 dùng test mới trên nguồn c1b1960, RC.9 dùng test binary từ launcher tại f0c2119. [Tái tạo workload](tests/sqlite_replay_benchmark.rs)
- Nhánh tin trùng có `raw_json` trước đây biên dịch lại câu UPDATE có nhiều CASE và hàm JSON cho mỗi tin. RC.9 giữ nguyên SQL và tham số, chuyển một câu này sang `prepare_cached`. Với 30 mẫu mỗi bản, median 166,658 → 23,470 ms, P95 210,429 → 25,330 ms. Phép chèn mới có 6 mẫu mỗi bản với median 16,134 → 16,114 ms. Không suy rộng thành tốc độ đồng bộ mạng.
- `MEDIA_STOP_FINAL_AB.json` dùng [fixture chuyển mã](tests/owned_media_regressions.rs) thay FFmpeg bằng tiến trình con đánh dấu sẵn sàng, chặn ghi stdin và ngủ 4 giây. Đo từ khi yêu cầu thoát đến join, 3 mẫu mỗi bản. RC.8 báo hoàn tất cleanup sau median 13 µs, nhưng child vẫn chạy và trả dữ liệu sau median 4.007,251 ms. RC.9 hủy và join sau median 20,399 ms, từ chối việc mới và báo 0 child còn giữ. Đây là lỗi tái hiện riêng, không phải phép đo thời gian thoát thông thường.

### Media tổng hợp và lựa chọn backend

Thư mục `Media/Reports/` lưu ba lượt độc lập của chế độ Media trong TestKit 2.0. Runner tạm gọi `scenario::run` với mode `media`, dùng FFmpeg 9.1, 240 frame H.264 tổng hợp, 1280 × 720, 30 fps, không mở thiết bị thật. Mỗi dòng đạt 3/3, đủ 240 frame và 0 tiến trình trong job khi kết thúc. Wall time có cả chi phí khởi động. CPU time cộng các luồng của job.

| Tác vụ | Backend | Median wall ms | Median CPU giây |
| --- | --- | ---: | ---: |
| Decode | software | 273 | 0,484 |
| Decode | D3D11VA với hwdownload | 372 | 0,172 |
| Decode | QSV | 1.022 | 1,016 |
| Encode | libx264 | 738 | 5,875 |
| Encode | QSV | 960 | 1,094 |
| Encode | Media Foundation | 1.091 | 0,828 |

D3D11VA, QSV encode và Media Foundation giảm CPU time nhưng đều tăng wall time trong workload này. Không có phép đo năng lượng, dropped frame hay tải gọi liên tục. Giữ đường software và chính sách Eco, Balanced, Performance hiện có. TestKit không cung cấp đối chứng về độ trễ chat đã đăng nhập hoặc hit rate texture theo từng profile.

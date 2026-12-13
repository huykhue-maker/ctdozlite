# Nhevio cho Windows 11 x64

Nhevio là bản tùy biến không chính thức của ctdozlite do Nguyễn Huy Khuê phát triển trên nhánh Lite, với ghi công upstream và giấy phép MIT hoặc Apache-2.0. Nhánh làm việc là `lite/implementation` trong fork `huykhue-maker/ctdozlite`. Máy mục tiêu là ASUS Vivobook S16 với Intel Core Ultra 5 125H, RAM 16 GB, SSD 512 GB và Windows 11 Home.

<a name="scope"></a>
## Phạm vi

- Giữ GUI, phiên đăng nhập QR, nhắn tin cá nhân và nhóm, đồng bộ lịch sử, gửi nhận ảnh và tệp, gọi thoại và video 1:1, thông báo và khay hệ thống.
- Bản Lite biên dịch với `--no-default-features --features lite`. Sync V2 tiếp tục dùng Wasmtime và Cranelift. Giữ Sync V2 cho đến khi có bằng chứng đầy đủ về độ tin cậy của Sync V1 trên dữ liệu được phép dùng.
- TUI, REST/MCP, tác nhân và tích hợp tự động hóa, lịch gửi, xem trước tài liệu trong app và trình cập nhật tự động thuộc Full. Lite giữ thao tác mở và lưu tệp.
- Ưu tiên bảo vệ phiên, RAM thấp, CPU thấp và pin. Giữ nguyên các hành vi giao thức đã xác minh. Chỉ bật tính năng bổ sung khi nó phục vụ trực tiếp phạm vi trên.
- Theo dõi [mức hoàn thiện và kiểm tra từng chức năng](docs/lite/FEATURE_COMPLETENESS.md).

<a name="delivery"></a>
## Ba sản phẩm bàn giao trên Windows

| Sản phẩm | Người dùng và điều kiện nhận |
| --- | --- |
| **Bộ cài Windows native** `Nhevio-Windows-x64-Setup.exe` | Sản phẩm chính dùng hằng ngày. Cài theo người dùng, có lối tắt, nâng cấp, phục hồi và gỡ theo các tiêu chí dưới đây. Không cần Rust, TestKit hoặc quyền Administrator. |
| **Portable Preview** `Nhevio-Windows-x64-Portable.zip` | Thử bản phát triển, kiểm tra hồi quy và làm đầu vào đã xác minh cho Setup. Giải nén riêng, xác minh manifest rồi chạy `START_NHEVIO.cmd` với hồ sơ thử trống. Kiểm tra thư mục dữ liệu thực tế trước khi thử. Không ghi đè hồ sơ bản cài. |
| **Developer TestKit** `Nhevio-Windows-x64-Developer-TestKit.zip` | Công cụ đo riêng với cùng binary Lite cần đối chiếu. Kiểm tra Standard trên hồ sơ tạm, hủy trước khi chạy và sau kiểm tra gói, bảo toàn kết quả từng phần. Không đưa fixture hay dependency TestKit vào sản phẩm chính. |

[Windows CI](.github/workflows/windows-lite.yml) và [build cục bộ](scripts/build-nhevio-windows.ps1) tạo hai ZIP. [Quy trình Setup](docs/lite/INSTALL_WINDOWS.md) dùng [script riêng](scripts/build-nhevio-installer.ps1), [đầu vào đã ghim](packaging/windows/portable-input.ps1) và [Inno Setup](packaging/windows/nhevio.iss). Nhận Portable RC.10 Preview cùng commit với checkout sạch và hash ZIP, EXE đã xác minh độc lập. RC.9 giữ mốc phục hồi riêng. Trước khi đổi phiên bản phải kiểm chứng lại nguồn, version, hash, manifest và đường phục hồi. Không bỏ kiểm tra đầu vào để đóng gói bản khác.

### Điều kiện nghiệm thu bộ cài

Dùng Windows 11 x64 với tài khoản thử riêng hoặc máy ảo dùng một lần và dữ liệu tổng hợp. Chạy [kiểm tra đầu vào](tests/installer-input.ps1) và [kiểm thử cài đặt](tests/installer-windows.ps1) theo [hướng dẫn](docs/lite/INSTALL_WINDOWS.md#nghiệm-thu). Ghi rõ có chạy `-LaunchGui` hay không. Các ca dưới đây cần cả kiểm thử tự động và thao tác thủ công.

| Ca thử | Kết quả phải quan sát được |
| --- | --- |
| Cài mới | Chạy dưới quyền thường, thử đường dẫn mặc định và Unicode. Kiểm tra PE AMD64, phiên bản, DLL app-local, manifest, giấy phép, ghi công, mục gỡ trong Settings và mở được GUI không qua cửa sổ CMD. Không tắt bảo vệ Windows. |
| Lối tắt | Start luôn có. Desktop mặc định bật khi cài mới, bỏ chọn thì không tạo. Startup mặc định tắt. Thử bật, tắt, cài lại và mở từ từng lối tắt. Kiểm tra icon, đích `App\Nhevio.exe`, thư mục làm việc gốc cài và `--gui --data-dir "%LOCALAPPDATA%\Nhevio\Data"` đã mở rộng. Không tạo trùng, ghi đè lối tắt ngoài phạm vi hoặc đổi hồ sơ. |
| Nâng cấp | Thử hai phiên bản đã xác minh. Kiểm tra từ chối khi EXE còn bị khóa. Thoát hẳn, sao lưu hồ sơ đầy đủ, cài cùng vị trí. So sánh dữ liệu trước lần mở đầu, sau đó kiểm tra migration, SQLite integrity, tài khoản, tin mẫu, tùy chọn, lối tắt và mở lại. Cài lại cùng phiên bản chỉ chứng minh cài lại. |
| Quay lại | Giữ riêng bản sao sau nâng cấp. Cài lại bộ cài cũ đã xác minh, phục hồi bản sao trước nâng cấp trên cùng máy và tài khoản. Kiểm tra khởi động, đọc tin mẫu và ghi lại. Không thử DB mới trực tiếp trên bản cũ. |
| Chẩn đoán tùy chọn | Theo [Runtime Log](RUNTIME_LOG_SPEC.md), mặc định bật cục bộ. Kiểm tra một tệp đúng hồ sơ và build. Thử công tắc Chẩn đoán sau khi thoát hẳn và mở lại, rồi thử `--no-runtime-log` và `NHEVIO_RUNTIME_LOG=off` riêng rẽ, xác minh không tạo hay nối thêm tệp, ứng dụng vẫn chạy. Chia sẻ chỉ theo lựa chọn người dùng. |
| Gỡ mặc định | Xóa ứng dụng, mục gỡ và các lối tắt do Setup quản lý. Giữ nguyên hồ sơ và log. Thử hủy, gỡ im lặng và cài lại. Không có xác nhận xóa riêng thì không xóa dữ liệu. |
| Gỡ kèm xóa toàn bộ dữ liệu cục bộ | Tùy chọn riêng, mặc định bỏ chọn. Hiện đường dẫn, phạm vi và cảnh báo mất dữ liệu, yêu cầu xác nhận rõ ràng lần cuối. Từ chối hoặc đóng hộp thoại phải giữ hồ sơ. Khi xác nhận, dừng tiến trình, xóa mọi dữ liệu của bản cài thuộc người dùng này, gồm tất cả tài khoản, phiên, khóa, SQLite và tệp phụ, cấu hình, cache, tệp tạm và log. Kiểm tra không còn dữ liệu và cài lại mở hồ sơ trống. |

Kiểm tra cả tệp bị khóa, đường dẫn không xác minh được và junction/symlink. Không đi theo liên kết ra ngoài, không báo sạch khi còn sót. Giữ nguyên hồ sơ Portable, TestKit, người dùng Windows khác, bản sao lưu và tệp người dùng tự xuất. **RC.9 chỉ giữ hồ sơ khi gỡ.** Xóa thủ công là hướng dẫn riêng cho RC.9. Luồng xóa có xác nhận của Preview còn chờ nghiệm thu Windows.

<a name="validation"></a>
## Mức xác minh

Chỉ coi tính năng hoàn tất khi đã đối chiếu tiêu chí ban đầu bằng các mức kiểm chứng cần thiết, kể cả thao tác thực tế khi có yêu cầu. Ghi từng mức theo phạm vi thay đổi và đúng bản đã thử. Dùng đạt, chưa đạt, chưa thử hoặc không áp dụng kèm lý do. Không suy rộng kết quả giữa các mức.

| Mức | Bằng chứng tối thiểu |
| --- | --- |
| Đã triển khai | Diff đáp ứng phạm vi, đã tự rà soát, nêu rõ giới hạn. |
| Đã kiểm chứng tổng hợp | Fixture tái hiện, kết quả trước và sau, kiểm thử liên quan và kiểm tra bất biến trên revision xác định. |
| Đã kiểm chứng Windows | Build và chạy bản tương ứng trên Windows x64. Ghi rõ từng ca tự động, thao tác GUI, thiết bị, DPI, cài đặt và kết quả. Wine hoặc Linux không thay thế bước này. |
| Đã kiểm chứng thực tế | Với luồng cần dịch vụ hoặc phần cứng, người được phép xác nhận kết quả đầu cuối trên máy hoặc điện thoại phù hợp, gồm mở lại khi liên quan lưu bền. Bỏ qua có lý do nếu tính năng không phụ thuộc thiết bị. |
| Sẵn sàng phát hành | Mọi tiêu chí áp dụng đều đạt trên ứng viên cụ thể. Có review độc lập và của chủ dự án, kiểm tra bảo mật, dependency, hiệu năng, giấy phép, chữ ký, rollback, không còn lỗi chặn. Lưu SHA mã ứng dụng và đóng gói, phiên bản, cấu hình, SHA-256 từng artifact và kết quả trong [bàn giao](HANDOVER.md#checkpoint). Chạy [kiểm tra bằng chứng](docs/lite/INSTALL_WINDOWS.md#evidence). Phát hành cần quyền riêng. |

## Tiêu chí kiểm chứng

| Hạng mục | Bằng chứng cần có |
| --- | --- |
| Build | Release MSVC AMD64 từ lockfile và checkout sạch, đối chiếu phiên bản, giấy phép và checksum của từng sản phẩm. |
| Bảo mật | Test dữ liệu phiên riêng biệt, tên tệp tải xuống an toàn, ranh giới Full/Lite và rà soát dependency theo đúng target. |
| Chức năng | Kiểm tra fixture và smoke CI. Xác nhận GUI, âm thanh, camera, thông báo và các luồng giữ lại theo [hướng dẫn Windows](docs/lite/RUN_LITE_WINDOWS.md). |
| Tài nguyên | Đo startup, idle/tray, cuộc gọi và sau cuộc gọi. So Working Set, Private Bytes, CPU, Disk I/O và tiến trình con trên cùng máy và điều kiện. [Quy trình đo](docs/lite/BENCHMARK_WINDOWS.md) |

Dung lượng EXE/ZIP là số đo phân phối. Dùng collector trên ASUS để xác nhận lợi ích RAM, CPU và pin. Mọi CI và smoke của dự án dùng fixture hoặc hồ sơ tạm. Không dùng tài khoản Zalo thật trong Cloud hoặc CI. Tuân theo [quy tắc bảo mật và bàn giao](AGENTS.md).

## Lịch sử phát triển TestKit

Các mốc dưới đây mô tả phiên bản tại thời điểm đo. Dùng [hướng dẫn hiện hành](tools/windows-testkit/README_VI.md) khi chạy TestKit.

### Phase 4 — Windows TestKit

`TestKit.exe` là công cụ Rust x64 riêng. Quick Test mặc định chạy bản Lite nguyên trạng khi online bằng hồ sơ tạm. Chế độ offline là chẩn đoán bổ sung. Chạy bằng quyền thường và giữ nguyên Execution Policy, Defender, SmartScreen, Registry và power plan.

Gói tích hợp gồm ứng dụng Lite, TestKit, launcher và tài liệu tiếng Việt. TestKit thu cấu hình máy thật và báo cáo hoàn toàn cục bộ theo schema có phiên bản. Người dùng chủ động gửi `AI_HANDOFF.zip`. Chỉ số thiếu nguồn có `null` và lý do. Các chỉ số chưa xác minh được trên ASUS được ghi là giới hạn. [Hướng dẫn TestKit](tools/windows-testkit/README_VI.md)

Full tổng hợp dùng harness riêng để đo dữ liệu SQLite, cuộn hội thoại, ảnh, cache và replay cursor offline. Media H.264 cũng dùng dữ liệu tổng hợp. Real Usage và Comparison yêu cầu người dùng đánh dấu các thao tác. Battery ghi mức xả toàn hệ thống khi có nguồn hỗ trợ.

### Phase 5–6 — Đo phần cứng thật và tối ưu vòng đời

TestKit 1.1 giữ phép đo startup, làm ấm và idle riêng. Phép đo bộ nhớ có nguồn PSAPI nhất quán và worker phụ đọc counter chậm. Báo cáo ghi độ phủ, overhead, median, peak, P95 và độ dốc. Express, Full, Real Usage, So sánh và Đo pin có chặng riêng. Kết quả Real Usage do người dùng xác nhận. So sánh gắn vào cây Zalo được người dùng chọn ở chế độ truy vấn.

Mọi đánh giá RAM, CPU và pin trên ASUS cần kiểm thử lại trên cùng điều kiện. Snapshot hội thoại vẫn dùng schema tương thích và luồng ghi nguyên tử. Media tiếp tục xử lý luồng truyền, còn GUI giữ khung hình có ích cho lần vẽ kế tiếp. [Đối chiếu Phase 5–6](docs/lite/phase-5-6.md)

### Phase 6.1 — TestKit 2.0

Express, Standard và Deep tự chạy kế hoạch theo chặng và xuất một `AI_HANDOFF_ALL.zip`. GUI hiển thị số chặng đã xử lý, kết quả, thời gian, ETA và mẫu tài nguyên mới nhất. Benchmark worker quản lý tiến trình của lượt đo bằng Job Object. Các thao tác cửa sổ dựa trên PID và HWND. Khôi phục từ khay dùng stdin riêng của hồ sơ tạm.

Standard là lựa chọn mặc định. Khi hủy, báo cáo giữ kết quả đã thu và ghi SKIP cho chặng chưa chạy. Real Usage cần xác thực và có người tham gia nên lượt tự động ghi SKIP. Đối chiếu với lượt cũ yêu cầu cùng chế độ, phạm vi và điều kiện phần cứng quan sát được. Báo cáo lượt lỗi hoặc đã hủy chỉ dùng để chẩn đoán.

Harness riêng đo production subsystems với dữ liệu tổng hợp từ 1.000 đến 50.000 tin nhắn. Báo cáo phân biệt cửa sổ Lite, fixture subsystem, codec app-local và số đo cần xác minh trên máy thật. [Hướng dẫn TestKit](tools/windows-testkit/README_VI.md)

## Nhevio Windows x64 Release Candidate

Giữ riêng phiên bản hiển thị, ID nội bộ và commit build. Portable giữ thư mục làm việc tương thích với hồ sơ cũ. Xem [hướng dẫn Windows và FFmpeg app-local](docs/lite/RUN_LITE_WINDOWS.md).

Giao diện dùng palette sáng và tối, bố cục đăng nhập thích ứng kích thước cửa sổ và điều hướng có nhãn. Các chế độ Eco, Balanced mặc định và Performance điều chỉnh ngân sách texture và chuyển động. TestKit ghi phần cứng, còn chính sách runtime chỉ sử dụng tín hiệu bộ nhớ và nguồn điện đã có. Nhật ký runtime mặc định ghi các sự kiện và bộ đếm cho phép vào hồ sơ Lite. [Schema nhật ký](RUNTIME_LOG_SPEC.md) [Thiết kế](DESIGN_SYSTEM.md) · [Hiệu năng](PERFORMANCE_BASELINE.md) · [Việc còn xác minh](KNOWN_ISSUES.md)

- Yêu cầu nghiệm thu tiếp theo và phạm vi Self-Diagnostic Log được lưu trong [DEVELOPMENT_REQUIREMENTS.md](DEVELOPMENT_REQUIREMENTS.md).

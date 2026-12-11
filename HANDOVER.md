# Bàn giao Zalo Lite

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

## Phase 4

- Quick online, Offline Test tùy chọn, Hardware Profiler, báo cáo schema 1 và ZIP tích hợp triển khai tại `588ac72`. Ứng dụng Lite giữ nguyên mã và dependencies. [Mã TestKit](tools/windows-testkit/README_VI.md)
- TestKit dùng Job Object để chỉ lấy mẫu và dọn cây tiến trình do công cụ mở. Dashboard mở offline. Gói AI loại trừ hồ sơ tạm và các file ngoài danh sách báo cáo. [CI Windows TestKit](https://github.com/huykhue-maker/ctdozlite/actions/runs/48766806471)
- Full/Media, Real Usage/Comparison và Battery là các mốc tiếp theo. Lượt đo trên ASUS cần kiểm tra hành vi tray và lấy số liệu RAM, CPU, GPU và pin thực tế. Ghi các giới hạn cùng phiên bản TestKit và SHA của ứng dụng khi so sánh.

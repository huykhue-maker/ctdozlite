# Việc còn xác minh

- Đã đối chiếu ZIP TestKit 2.0 gốc với bản build `8800868`. Cần báo cáo mới cùng điều kiện khi thử RC và các lượt riêng sau đăng nhập, sau media và sau cuộc gọi. [Baseline](PERFORMANCE_BASELINE.md)
- Cần kiểm tra Windows desktop ở DPI 125–200%, màn hình 120 Hz, IME tiếng Việt, tray, Sleep/Wake, QR, Sync V1/V2 và thiết bị nghe gọi trên hồ sơ thử nghiệm. Fixture kiểm tra luồng tổng hợp ở phạm vi riêng.
- Chưa thực hiện tra cứu nhãn hiệu bên ngoài dự án. Tên Nhevio chưa xuất hiện trong checkout trước mốc đổi tên.
- Artifact thử nghiệm chưa ký số. Giữ cơ chế bảo vệ mặc định của Windows.
- Hiệu quả GPU, codec và pin cần đủ lượt đo trên phần cứng thật. FFmpeg cài cạnh EXE theo hướng dẫn tiếng Việt. [Chạy trên Windows](docs/lite/RUN_LITE_WINDOWS.md)
- Runtime Log schema 1 đo tiến trình chính, GUI, snapshot SQLite, WebSocket, Wasmtime và các supervisor codec. GPU, power attribution, bộ nhớ cây tiến trình, SQLite lock waits và media theo phiên lưu `null` hoặc chưa có hook. Thời gian Sync V2 transform và ghi SQLite hiện được đo chung. Xem bảng nguồn và giới hạn trước khi dùng các con số. [Runtime Log Spec](RUNTIME_LOG_SPEC.md)

- RC.8 cần Windows MSVC và Independent Audit CI. Khi kiểm tra lại tại `d596669`, API dispatch của cả hai workflow vẫn trả HTTP 422 `Actions has been disabled for this repository`. Hai workflow thuộc nhánh `lite/implementation` và chưa có trên nhánh mặc định `main`. [Mốc đã xác minh và bước tiếp](HANDOVER.md)
- Các tuyến mạng nền RC.8 đã có fixture Loopback cho WS, lp_chat/lp_control dùng chung gate và retry theo HTTP. Login/sync thực tế, quota theo nhiều API, hoạt động với thiết bị media thật và DPAPI migration RC.7 → RC.8 vẫn cần kiểm tra ở Windows. Thread count, GPU/backend và CPU/RAM codec theo tiến trình con chưa được thêm vào Runtime Log.

- Lượt ASUS ngày 12/12/2026 đã có launcher Windows x64 cục bộ và phép đối chứng SQLite độc lập. Lượt cài Rust `1.100.1` gặp timeout khi tải các thành phần ghim. Cần chạy launcher sau khi toolchain sẵn sàng để xác minh hai ZIP, regression và Runtime Log A/B, rồi lấy TestKit Standard trước khi điều chỉnh profile. [Bàn giao](HANDOVER.md) · [Baseline](PERFORMANCE_BASELINE.md)

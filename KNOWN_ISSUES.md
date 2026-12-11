# Việc còn xác minh

- Đã đối chiếu ZIP TestKit 2.0 gốc với bản build `8800868`. Cần báo cáo mới cùng điều kiện khi thử RC và các lượt riêng sau đăng nhập, sau media và sau cuộc gọi. [Baseline](PERFORMANCE_BASELINE.md)
- Cần kiểm tra Windows desktop ở DPI 125–200%, màn hình 120 Hz, IME tiếng Việt, tray, Sleep/Wake, QR, Sync V1/V2 và thiết bị nghe gọi trên hồ sơ thử nghiệm. Fixture kiểm tra luồng tổng hợp ở phạm vi riêng.
- Chưa thực hiện tra cứu nhãn hiệu bên ngoài dự án. Tên Nhevio chưa xuất hiện trong checkout trước mốc đổi tên.
- Artifact thử nghiệm chưa ký số. Giữ cơ chế bảo vệ mặc định của Windows.
- Hiệu quả GPU, codec và pin cần đủ lượt đo trên phần cứng thật. FFmpeg cài cạnh EXE theo hướng dẫn tiếng Việt. [Chạy trên Windows](docs/lite/RUN_LITE_WINDOWS.md)
- Runtime Log schema 1 đo tiến trình chính, GUI, snapshot SQLite, WebSocket, Wasmtime và các supervisor codec. GPU, power attribution, bộ nhớ cây tiến trình, SQLite lock waits và media theo phiên lưu `null` hoặc chưa có hook. Thời gian Sync V2 transform và ghi SQLite hiện được đo chung. Xem bảng nguồn và giới hạn trước khi dùng các con số. [Runtime Log Spec](RUNTIME_LOG_SPEC.md)

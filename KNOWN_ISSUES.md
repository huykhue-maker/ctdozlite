# Việc còn xác minh

- Cần ZIP TestKit 2.0 gốc của ASUS để tái tính baseline người dùng báo.
- Cần kiểm tra Windows desktop ở DPI 125–200%, màn hình 120 Hz, IME tiếng Việt, tray, Sleep/Wake, QR, Sync V1/V2 và thiết bị nghe gọi trên hồ sơ thử nghiệm. Fixture kiểm tra luồng tổng hợp ở phạm vi riêng.
- Chưa thực hiện tra cứu nhãn hiệu bên ngoài dự án. Tên Nhevio chưa xuất hiện trong checkout trước mốc đổi tên.
- Artifact thử nghiệm chưa ký số. Giữ cơ chế bảo vệ mặc định của Windows.
- Hiệu quả GPU, codec và pin cần đủ lượt đo trên phần cứng thật. FFmpeg cài cạnh EXE theo hướng dẫn tiếng Việt. [Chạy trên Windows](docs/lite/RUN_LITE_WINDOWS.md)

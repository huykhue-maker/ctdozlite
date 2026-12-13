# Lộ trình Nhevio Windows

- A. Duy trì TestKit 2.0 và [baseline Windows](PERFORMANCE_BASELINE.md). Đối chiếu số đo ASUS tại chỗ. Theo [checkpoint](HANDOVER.md#checkpoint) để biết kết quả và phần còn thiếu.
- B. Nhevio Release Candidate, nhận diện, About, launcher, tương thích dữ liệu và artifact portable.
- C. Tổ chức lại nền giao diện, đăng nhập, điều hướng, workspace chat và Settings. Kiểm tra bằng fixture đồ họa và trên laptop.
- D. Định lượng điểm nghẽn rồi tối ưu. Ưu tiên công việc lặp lại có thể đo khi chưa đăng nhập và tài nguyên sau media.
- E. Eco/Balanced/Performance dùng khả năng phát hiện được và fallback ổn định. Chỉ bật thay đổi đã có căn cứ.
- F. Xác minh reconnect, Sleep/Wake, khay, thoát và bàn giao chẩn đoán tại chỗ.
- G. Windows CI, ZIP portable, license và SHA-256. Ưu tiên bộ cài per-user cho sử dụng hằng ngày. Nghiệm thu riêng [Setup, Portable Preview và Developer TestKit](PROJECT_SPEC.md#delivery).

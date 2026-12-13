# ADR-0005 — Nâng cấp và gỡ Nhevio Preview

- Đề xuất ngày 13/12/2026 cho [tiêu chí Windows](../../PROJECT_SPEC.md#delivery). Kế thừa [ADR-0004](0004-nhevio-user-setup.md) và giữ nguyên đường phục hồi RC.9. Chờ review độc lập và Windows thật.

## Quyết định

- Dùng đúng phiên bản Lite từ mã nguồn khi tạo Portable và Setup. Chỉ nhận RC.10 Preview có thứ tự xác định, Git SHA và SHA-256 ZIP, EXE độc lập. Giữ ID HKCU, quyền thường, không chạy CMD. Không tự nhận hash khai báo trong ZIP hoặc biến một Preview thành bản phát hành.
- Cài lại cùng vị trí. Từ chối đích không an toàn, phiên bản trước không xác định, hạ cấp, lối tắt khác đích và khóa đang mở. Tắt tùy chọn mở ngay theo mặc định. Setup không di chuyển hồ sơ hoặc chạy migration. Thử nâng cấp với bản sao đầy đủ, khi cần quay lại thì giữ riêng dữ liệu mới, gỡ giữ hồ sơ, phục hồi bản sao cũ cùng máy và người dùng rồi chạy bản cũ. Không tự sao lưu khóa sang nơi khác, không ép dừng ứng dụng, không hạ schema.
- Chỉ sau khi gỡ tương tác đã được chấp nhận, hỏi riêng hai lần, mặc định giữ. Chỉ xóa cây Data cố định của tài khoản Windows hiện tại, không lấy đường dẫn từ tham số hoặc cấu hình. Không dùng wildcard UninstallDelete hoặc lệnh shell. Kiểm tra trước toàn cây, từ chối liên kết, khóa, đường dẫn mơ hồ. Kiểm tra lại khi xóa bằng handle, giữ các thư mục cha, xác minh kết quả. Nếu phát sinh lỗi giữa chừng có thể đã xóa một phần, phải báo rõ. Đây là xóa tệp, không bảo đảm xóa vật lý trên SSD. Không tự xóa kho tùy chỉnh ngoài Data vì không thể chứng minh quyền sở hữu.

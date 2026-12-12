# ADR-0004 — Bộ cài theo người dùng cho Nhevio

- Trạng thái đề xuất để thử trên Windows, ngày 12/12/2026.
- Bối cảnh và bằng chứng ở [bàn giao ASUS](../lite/ASUS_RC9_AUDIT.md) và [hướng dẫn cài](../lite/INSTALL_WINDOWS.md).

## Quyết định

Inno Setup 7.1 x64 đóng gói đúng Portable RC.9 đã ghim. Dùng cấu hình riêng để không đổi installer upstream, ID gỡ cài đặt riêng và HKCU. Giữ nguyên EXE có icon và Windows GUI subsystem. Mỗi lối tắt dùng cùng đích, thư mục làm việc và tham số. Windows tự nhóm Taskbar theo ứng dụng vì binary không đặt AppUserModelID Windows tường minh. Giá trị egui `ctdozlite` được giữ nguyên. Kiểm tra ghim và mở lại trên Explorer thật.

Chọn `--data-dir` tường minh vì `src/data_dir/windows.rs` có thể chọn vị trí ghi được theo thư mục hiện hành hoặc ưu tiên cấu hình Portable. Hồ sơ bản cài nằm ngoài cây do Setup quản lý và luôn tồn tại sau khi gỡ. Không chạy CMD, sao chép phiên tự động hay thay đổi cơ chế cập nhật Full. Khi đổi bản cần cập nhật cùng nhau mã băm, phiên bản, nguồn, manifest và kiểm thử rollback.

## Phương án khác

NSIS cũng làm được shortcut và cài theo người dùng, có compiler Linux. Tuy nhiên phải tự duy trì thêm logic ghi thông tin gỡ cài đặt, cập nhật và hoàn tác khi lỗi. Inno có sẵn các cơ chế này và tiền lệ trong `packaging/windows/installer.iss`. Đổi lại cần compiler Windows, còn thử dưới Wine chỉ kiểm tra được một phần. Không cài chung với bản Portable cũ. Bản sao hồ sơ trước nâng cấp là đường khôi phục nếu schema dữ liệu thay đổi.

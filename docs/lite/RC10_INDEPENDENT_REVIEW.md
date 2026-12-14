# Rà soát độc lập Nhevio RC.10 Preview · 14/12/2026

Phạm vi là 11 commit từ `5032606` đến mốc `6a43be172bf16ee0aa580ab026124558cdc31df9` trên `lite/implementation`. Ba lượt review độc lập chia theo dữ liệu/SQLite, quyền sở hữu phiên/GUI và danh sách thành viên/Windows. Các ca tham chiếu sử dụng dữ liệu tổng hợp, không mở tài khoản, hồ sơ hay dữ liệu cá nhân. Không thay chứng thực, giao thức lấy danh sách hoặc quyền xem được cấp. Không sửa `main`, RC.9 hay phát hành bản cài.

| Ưu tiên | Quan sát ở mốc rà soát | Bằng chứng kiểm tra |
|---|---|---|
| P0 · ranh giới phiên | Ô soạn còn nội dung khi tạo phiên mới; đổi tài khoản có thể giữ trạng thái sửa tin. | Hai ca chạy qua bộ nhận sự kiện GUI thật trên hồ sơ tạm: đỏ trên mốc gốc, xanh sau khi đặt lại trạng thái theo phiên. Đối chứng làm mới cùng tài khoản không xóa nháp. |
| P0 · chuyển và đóng hội thoại | Đi qua Danh bạ có thể mang nháp A sang B; xác nhận xóa/rời dựa vào chỉ số cũ có thể chuyển ô soạn sai đích. | Ca đầu-cuối GUI trên hồ sơ tạm, có nháp chữ, trả lời, tệp chờ, kết quả đến muộn, đích khóa, sai loại đích và hàng đã bị xóa. Không thực hiện xóa dữ liệu hoặc rời nhóm thật. |
| P0 · danh sách được phép | Cache hoặc avatar ghép cũ có thể theo sau lần làm mới chỉ còn một phần hoặc rỗng. | Bộ ca roster đối chiếu danh sách tường minh, thiếu dữ liệu, nguồn mâu thuẫn, mở lại SQLite và kết quả tới trễ. Tổng thành viên độc lập với số người được hiển thị; không suy ra quyền thực chỉ từ chênh lệch. |
| P0 · nội dung đã ẩn | Đường ghép lịch sử, khôi phục trích dẫn hoặc cập nhật dữ liệu muộn có thể đưa lại nội dung bị ẩn. | Dữ liệu giả lập kiểm tra cả nạp nguội, mở lại SQLite và GUI, phân biệt trạng thái kết thúc với tin còn hiển thị. Không quét/xóa vật lý dữ liệu cũ hoặc thay hành vi đã định với tin đến. |
| P1 · thẻ và làm giàu muộn | Ảnh không phù hợp có thể đi theo trích dẫn danh thiếp; kết quả OA đến trễ không đủ bằng chứng về chủ sở hữu và nguồn. | Fixture kiểm tra thẻ hợp lệ, kết quả trước/sau đổi phiên, mã lưu trữ và tài liệu hiện hành. Không thử tải từ dịch vụ hoặc mở link thật. |

## Kiểm tra tích hợp trên Linux

- Debian 13 x64, Rust 1.100.1, lockfile không đổi. Cây mã kiểm thử: `4e1fff70c984a668312bd89629146b1236a61936`; tài liệu bổ sung sau không đổi mã. Chạy `cargo test --offline --locked --no-fail-fast` cho Full và thêm `--no-default-features --features lite` cho Lite, mỗi bộ chạy tuần tự.
- Lite lượt đầu: **520 đạt, 1 lỗi, 4 phép đo bỏ qua**. Hai ca Unix domain socket bị môi trường chặn trên nền gốc và đã tách khỏi lượt tích hợp (lỗi hệ điều hành `PermissionDenied`); fixture TCP loopback vẫn chạy. Các ca sửa mới đều đạt.
- Ca lỗi `rc10_cache_failure` thỉnh thoảng thiếu sự kiện trong log. Lặp đúng binary Lite trên máy này: **29 đạt, 1 lỗi trong 30 lượt** (một lượt riêng 6/6 đạt). Đường ghi dùng hàng đợi có thể bỏ sự kiện khi tranh chấp; mã log và ca kiểm thử này không đổi trong diff. Không sửa ngưỡng, xóa ca hay gọi toàn bộ kết quả là xanh.
- Kiểm tra lại trọn bộ trên cùng cây mã: **Lite 521 đạt, Full 579 đạt**, mỗi bộ 4 phép đo không chạy, không có lỗi trong các lượt này. Lần lỗi Lite và lượt lặp chẩn đoán ở trên vẫn là bằng chứng chưa ổn định.
- `python3 scripts/check_invariants.py`: **8/8 đạt**. Chưa chạy Windows, thiết bị hoặc kiểm chứng bộ cài ở SHA mới.

## Còn mở trước khi phát hành

- Chạy [một lượt nghiệm thu Windows](RC10_LOCAL_ACCEPTANCE.md) trên đúng SHA, trên hồ sơ thử. Những kiểm tra popup Windows, hộp chọn tệp, khay, IME, thiết bị media và bộ cài không được suy từ kết quả Linux.
- Đồng bộ V1/V2, gói muộn, Android `-1`, màn hình treo hoặc chênh lệch danh sách dưới đúng quyền của tài khoản thử vẫn cần đối chứng được phép. Không tự mở rộng quyền xem, gửi tin hoặc gọi thật để thay cho fixture.
- Không suy đoán quyền từ tổng thành viên hoặc phục hồi thẻ không có nguồn định danh. Kết quả cache lẫn lộn, trích dẫn không xác định duy nhất, lịch sử chưa tải và thứ tự hoàn tất ghi nháp SQLite vẫn cần nghiệm thu riêng.
- Cần review và nghiệm thu trước khi phát hành theo [điều kiện dự án](../../PROJECT_SPEC.md#validation). Không thay phụ thuộc trong lượt này.

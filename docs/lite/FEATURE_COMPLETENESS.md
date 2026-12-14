# Chất lượng chức năng Lite · RC.10 Preview

Cập nhật hàng liên quan khi đổi hành vi. Ghi bản thử, đường đi, phép thử phân biệt đúng và sai, bằng chứng còn thiếu. P0 là toàn vẹn dữ liệu hoặc quyền, P1 là tác vụ hằng ngày, P2 là tiện ích. **Mã** chỉ xác nhận có đường xử lý, **tổng hợp** chỉ xác nhận ca đã thử trên Cloud, **một phần** còn giới hạn cụ thể. W cần Windows, D cần thiết bị và tài khoản thử được phép, E cần thêm bằng chứng. Chưa chứng nhận tương đương Zalo PC.

## Phạm vi và nguồn

- [Phạm vi Lite](../../PROJECT_SPEC.md#scope), nguồn nền `50326066`, [quan sát Windows](RC10_WINDOWS_VALIDATION.md) tại `1542152` và `c4b14ee`. [Mã upstream](https://github.com/ctdoteam1110/ctdozlite/blob/f8c797f6820a40c476b7d50d25b05873e16ba0dc/src/sync_proto.rs#L2187-L2213) và [fixture](https://github.com/ctdoteam1110/ctdozlite/blob/f8c797f6820a40c476b7d50d25b05873e16ba0dc/tests/sync_v2_protocol_regressions.rs#L305-L326) hỗ trợ nhận diện hành động giới thiệu người dùng. Không suy ra quyền nhắn từ tên, ảnh hay params.
- [Zalo Help](https://help.zalo.me/) và [Zalo PC](https://zalo.me/pc) trả 403 từ mạng Cloud ngày 13/12/2026. Zalo Help vẫn trả 403 ngày 14/12. Chờ đối chiếu hướng dẫn công khai ở môi trường truy cập được. Các tiêu chí dưới đây thuộc Nhevio. Chưa xác nhận cách Zalo PC xử lý trường thiếu hay tính năng ngoài phạm vi.

## Đường đi chung

Trong `src/`, **L** đi từ socket hoặc lịch sử qua `chat::{merge_previews, merge_group_history, parse_chat_message}` vào `Thread.messages` và `ChatMessage`. **S** là `store::persist_threads` → `StoredMessage::from` → SQLite → `hydrate_thread_messages`. **G** là `gui/workspace.rs` và `gui/messages.rs` → thao tác → `WorkerCmd` → `gui/worker.rs` → `GuiEvent` trong `gui.rs`. **B** là nhập V1 qua backup hoặc V2 qua `history_sync::decode_sync_v2_proto_message` vào SQLite. Mã số bản lưu, giao thức trực tiếp và V2 có nghĩa khác nhau. Ca L không chứng minh B. Tên kiểm thử dưới đây nằm trong `tests/` trừ khi ghi rõ.

| Mức · chức năng | Đường đi và trạng thái | Điều kiện nghiệm thu còn phải đối chiếu |
|---|---|---|
| P0 · ID, phân trang, gửi, nhận | L/B → S → G, `message_model`, `history_pagination_regressions`, `message_identity_integration`, `rich_card_regressions` tổng hợp | W/D gửi hai tin giống nhau cùng giây, nhận lại cùng ID, mở lại và cuộn qua ranh giới trang. Giữ hai tin, mỗi ID một lần. Lỗi gửi không hiện đã nhận |
| P1 · danh thiếp | L và V2 → `chat/contact.rs` → S → `gui/messages/contact.rs`, tổng hợp. V1, thẻ cũ mất trường và mở hồ sơ còn E | W/D giữ tên, mô tả sau mở lại. Chỉ sao chép tên khi có tên. Thiếu tên hiện trạng thái thiếu. Không mở URL từ ID |
| P1 · vị trí | L → `ChatMessage.location` → S → G, `location_map_integration` | W/D tọa độ hợp lệ mở đúng vị trí, dữ liệu sai không tạo điểm giả. Thu hồi không hiện lại bản đồ |
| P1 · bình chọn | L `group.poll` → S → G `render_poll_card`, `poll.rs`, mã. Chi tiết cập nhật riêng | D so sánh lựa chọn sau bỏ phiếu, lỗi mạng, khóa phiếu và mở lại. Không coi nhãn dự phòng là kết quả |
| P1 · album, ảnh, GIF | L/B → S → G `album_run_lengths`, `render_photo_album_grid`, `owned_media_regressions`, một phần | W/D đúng thứ tự, chú thích, bản gốc và chỉ số khi mở, kể cả album qua hai trang, ảnh hỏng và thu hồi |
| P1 · liên kết, OA | L → `link_*`, `oa_card` → S → G, `oa_ui_regressions` | W/D URL dài, thiếu ảnh, hành động lạ và thẻ liên hệ không bị nhầm. Chỉ mở đích được hỗ trợ theo thao tác |
| P1 · video, thoại | L/B → S → G → media/audio, `ui_media_issue_regressions`, một phần | W/D phát, dừng, đổi hội thoại, mất thiết bị âm thanh, URL hết hạn. Không tiếp tục phát sai tin |
| P1 · tệp | L/B → S → G mở hoặc lưu, `backup_store_regressions` | W/D tên dài, hủy lưu, mất quyền, thiếu tệp, mở lại ngoại tuyến. Báo lỗi thay vì báo đã lưu |
| P2 · sticker, emoji | L → S → G → FetchStickerImage, mã | W/D ký tự ghép, sticker thiếu cache, mã lạ. Vẫn đọc được chữ, không đổi danh thiếp thành sticker |
| P1 · trả lời, chuyển tiếp | L → `extract_quote_reply_fields` → S → G → `forward_message`, `test_message_forward` | W/D nhảy đúng tin, xử lý gốc đã mất, đích không hợp lệ, lỗi gửi. Không chuyển nhầm dữ liệu sang hội thoại khác |
| P0 · thu hồi, xóa, tự xóa | L → `apply_recall_merge` → S → G, một phần | D thử đến đảo thứ tự và mở lại. Không phục hồi ảnh hoặc hành động từ cache sau khi nội dung bị xóa |
| P1 · cảm xúc, nhắc tên | L → S → G `reactions_dialog`, `mention_names`, mã | W/D thêm, gỡ, nhiều người trùng tên, mention Unicode và mọi người. So số lượng sau refresh và lỗi mạng |
| P1 · hệ thống, sự kiện nhóm | L/B → System, Action, WebContent → S → G, một phần | W/D đổi tên, thành viên, loại lạ. Hiện nhãn an toàn, không lộ JSON, không suy ra danh sách thành viên từ thông báo |
| P0 · cá nhân, nhóm, sắp xếp, bộ nhớ | L → Thread → `hydrate_gui_thread_summaries` → G, `rc10_cache_failure`, một phần | W/D snapshot cũ không đổi nhóm thành cá nhân, không đảo tin cuối hoặc ghim. So riêng hội thoại có tin trong DB và phần đã nạp |
| P1 · thành viên | metadata → `chat/roster.rs` → presentation → S → GroupMembersLoaded → header/drawer, `rc10_group_members`, một phần | D tổng, ID duy nhất, số hồ sơ và trạng thái phải phân biệt. Làm mới, lỗi, đổi tài khoản, khởi động lại không làm sai tổng. Thiếu ID còn E |
| P1 · ảnh đại diện, thumbnail | cache hoặc worker → hàng đợi texture → `gui/theme.rs` và G, một phần | W/D xem kiểm tra cuộn bên dưới. Phân biệt eviction, thiếu cache, HTTP và decode |
| P0 · đồng bộ | socket → V2/V1 → B → S → G, `rc10_sync`, `sync_protocol_regressions`, một phần | D hủy, thử lại, gói muộn và không rõ chủ. Kiểm tra tương quan, lô cuối lỗi, nhập lại, số hàng lưu. Không kết luận từ thời gian chờ |
| P1 · tìm kiếm, điều hướng, phím, menu | danh sách và G → `message_navigation` → trang S, mã | W tìm có dấu, tin ngoài trang, Esc đóng đúng lớp, Enter và Shift+Enter, chuột phải và focus khi co cửa sổ. Không kích hoạt nhầm sau đổi hội thoại |
| P1 · ghim, ẩn, tắt âm | Thread → G, `mute_sync_regressions`, một phần | W/D mở lại, PIN sai và bỏ ghim, thứ tự và riêng tư. `maybe_refresh_board_pins` rỗng cần xác minh luồng thay thế trước khi kết luận lỗi |
| P0 · thông báo, khay, phiên | L → `mask_chat_notification_payload` → Windows → G, không dùng S làm nguồn phát lại | W/D khóa, tắt âm, đọc, nhấp thông báo và đăng xuất. Không phát lại lịch sử hay lộ nội dung đã che |
| P1 · cài đặt, giao diện | G → cấu hình → khởi động, `theme.rs`, Runtime Log. Windows đã thử công tắc trên bản cũ | W kiểm tra sáng, tối, màu riêng, DPI, tắt log qua thoát khay, QR và đổi hồ sơ không dùng chung cache |
| P1 · gọi 1:1 | socket → call/audio → G, lịch sử cuộc gọi qua S, mã | W/D từ chối, nhận, kết thúc, mất mic/camera, giải phóng thiết bị, kiểm tra nhãn lịch sử. Không thử gọi trong Cloud |

## Bằng chứng và bàn giao Codex Local

- Nền `50326066` với fixture tổng hợp. Thẻ có ảnh thành Photo, thẻ thiếu URL mất nhãn, ID đính kèm V2 thành sticker, snapshot lưu Contact thành text. Hai tin cùng nội dung, cùng giây, khác ID có hai dòng SQLite nhưng chỉ một tin sau hydrate. `rich_card_regressions` kiểm tra nhập và nạp lặp, loại tin, JSON lỗi, phân biệt link/cuộc gọi. Giữ schema, dùng title, description và thumb sẵn có. Giới hạn hiển thị 256 và 512 ký tự, không tải ảnh hồ sơ. Không khôi phục được trường đã mất từ bản cũ.
- Nền `4a1f8e2`. Một trang SQLite cũ làm tin đã thu hồi thành Contact, URL còn sót làm tin đã xóa thành Video. Sau sửa, `rich_card_regressions` kiểm tra cả nạp nguội lẫn nạp đè khi GUI giữ trạng thái mới hơn. Kiểm tra chỉ số và kích thước album theo ID sau hai lượt nạp. Thứ tự SQLite khi trùng thời điểm không xác định, lưới sắp theo index. Từ chối giá trị ngoài u32 từng bị cắt thành chỉ số hợp lệ. W/D thử thu hồi tin đi chứa ảnh, trả lời, danh thiếp, cuộn lại và mở ngoại tuyến. Kiểm tra ảnh, nút mở và nội dung trích dẫn không xuất hiện lại. Không thay đổi chính sách với tin đến đã được đánh dấu thu hồi.
- W dùng Developer TestKit riêng, binary TestKitFixture với `--preview-ui <hồ-sơ-tạm> cards light 1080 700`, lặp với dark và DPI 100/125/150%. Cloud Xvfb trước sửa chỉ thấy mô tả ở thẻ đầu. Sau sửa thấy cả tên lẫn mô tả, tên dài xuống dòng, thẻ trống không có nút sao chép. Unit egui đo 110, 180 và 282 điểm. Kiểm tra clipboard, cuộn, menu và mở lại ngoại tuyến trên Windows.
- Nền `d5528c7`. Hai fixture nhóm lỗi trước sửa. Khi cả hai trường tồn tại, chỉ lấy thêm ID từ memberVerMap hợp lệ chứa toàn bộ memVerList đã chuẩn hóa và có số mục bằng totalMember cùng phản hồi. Hai nguồn lệch vẫn là Partial, kể cả bằng tổng. Nếu bất đồng không gộp tùy ý hoặc xóa danh sách cũ theo kết quả rỗng mâu thuẫn. Không phân trang suy đoán. D kiểm tra `GROUP_ROSTER.input` sau làm mới và so với `returned`, `loaded`, `coverage`.
- Nền `b1e3372` với `avatar_demand_tests`. Viewport 220 × 200 điểm, 320 hàng cách nhau 32 điểm. Số khóa yêu cầu trong mỗi lượt vẽ giảm từ 320 xuống 7 ở đầu danh sách, sau sửa 7 ở cả bốn vị trí 0, 150, 313, 0. Không có worker hay mạng trong phép đo này. Đợt 320 avatar trước đây loại thumbnail đầu, sau sửa giữ thumbnail. Vẫn giới hạn 32 mục, xả tối đa 12 mỗi khung. `avatar_cache_tests` kiểm tra ưu tiên cache mới và cách ly thư mục. Không suy ra FPS hay tỷ lệ lỗi trên máy thật.
- W/D dùng hồ sơ thử tách biệt. Mở nhóm lớn, cuộn nhanh xuống rồi lên, đổi nhóm và mở ảnh tin nhắn. Đối chiếu `image_stages` trước và sau theo lượt, không suy số người từ số lần tải. So riêng danh sách thiếu ID và ảnh chưa hiện. Không lưu định danh vào biên bản.
- D theo [biên bản](RC10_WINDOWS_VALIDATION.md) từng lượt. Tách chờ, tải, nhập, lưu và mở lại. Gói không rõ chủ vẫn bị bỏ qua. Không suy ra nguyên nhân lỗi Android `-1`. Cổng phát hành và VM bộ cài theo [PROJECT_SPEC](../../PROJECT_SPEC.md#delivery). Không chạy Setup lên RC.9.


## Kiểm chứng ngày 14/12/2026

Cloud Linux, Rust 1.100.1, nền `4a1f8e2` và diff trên, không đổi schema. Tự rà soát, chưa có review độc lập. Có thể revert từng mốc mã theo thứ tự ngược trên bản thử. Không ghi đè DB người dùng.

- Đích Lite 83 ca đạt gồm rich_card_regressions, location_map_integration, backup_store_regressions, owned_media_regressions, history_pagination_regressions và message_identity_integration. Fixture máy chủ bản đồ cần loopback.
- `cargo test --offline --locked --no-fail-fast -- --test-threads=1` với Full đạt 531 và với `--no-default-features --features lite` đạt 473. Mỗi bản bỏ qua 4 phép đo, cả bốn đã chạy riêng thành công trên Lite bằng `--lib --test rc10_correctness_log --test sqlite_replay_benchmark -- --ignored --test-threads=1 --nocapture`. SQLite phát lại 2.048 dòng qua 5 lượt trùng vẫn giữ đúng dữ liệu.
- Tại mốc nguồn nhóm, 5 tiến trình Linux debug × 128 sự kiện GROUP_ROSTER có trung vị thời gian phía gửi 9,68 µs khi tắt log và 52,67 µs khi bật, ghi đủ mỗi lượt. Không tính thời gian ghi nền vào thời gian phía gửi. Không suy ra chi phí trên Windows.
- `python3 scripts/check_invariants.py` đạt 8/8. `cargo clippy --offline --locked --all-targets --message-format=short` cả hai cấu hình còn cảnh báo, không thấy cảnh báo mới so với nhật ký trước. RustSec ngoại tuyến `9af89d8` ngày 11/12, bỏ kiểm tra yanked. Không có mục vulnerability, còn 7 cảnh báo unmaintained và 2 unsound của lru. Cần kiểm tra mới trước khi phát hành.

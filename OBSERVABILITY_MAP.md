# Ánh xạ instrumentation của Nhevio

Các chuỗi event và operation là API báo cáo. Duy trì bảng khi đổi hook hoặc đổi đơn vị. [Schema và cách dùng](RUNTIME_LOG_SPEC.md)

| Event hoặc metric | Nguồn | Phạm vi và regression |
| --- | --- | --- |
| STARTUP_BEGIN, SHUTDOWN_BEGIN, SHUTDOWN_COMPLETE | `src/main.rs`, `src/lifecycle_diagnostics.rs` | Sau khi lấy khóa hồ sơ, sau khi GUI trở về và sau cleanup. `nhevio_diagnostics_regressions` kiểm tra append và kết thúc. |
| FIRST_WINDOW_VISIBLE, APPLICATION_READY, WINDOW_MINIMIZED, WINDOW_RESTORED, TRAY_ENTER, TRAY_EXIT, IDLE_BEGIN, IDLE_END | `src/gui.rs`, eframe `App::update`, Windows tray handlers | Mốc GUI và trạng thái viewport, không dùng dữ liệu thao tác. TestKit đo cửa sổ từ ngoài và dùng hồ sơ riêng. |
| LOGIN_BEGIN, LOGIN_COMPLETE, LOGIN_FAILED | `src/gui/worker.rs`, `src/gui.rs` | Bắt đầu yêu cầu QR hoặc mật khẩu và kết quả GUI. Không nhận credential, QR hoặc lỗi thô. |
| SYNC_REQUESTED, SYNC_FALLBACK, phone_sync | `src/history_sync.rs`, `src/gui/worker.rs` | Chọn đường đồng bộ, thời lượng và số tin mới đã ghi kể cả khi kết quả chưa đầy đủ. |
| SYNC_CURSOR_HELD, SYNC_HISTORICAL_CONTROLS_SKIPPED, SYNC_REQUEST_STOPPED | `src/chat/control_page.rs`, `src/chat.rs`, `src/socket.rs`, `src/call.rs` | Trang lồng, lỗi trang, lịch sử ban đầu, GET lỗi. `rc10_sync` dùng JSON và loopback. |
| SYNC_CORRELATION_MISSING, SYNC_V2_STALE_CONTROL, SYNC_V1_PACKAGE_UNSCOPED | `src/chat.rs`, `src/history_sync.rs`, `src/history_sync/{v1,v2}.rs`, `src/gui/worker.rs` | Định danh mơ hồ, sai lượt, gói ngoài lượt. `rc10_v2` và `sync_protocol_regressions`. |
| SYNC_V2_QUEUE_FULL, SYNC_V2_TRACKING_FULL, SYNC_V2_METADATA_RETRY | `src/history_sync/v2.rs` | Giới hạn hàng đợi và dấu trùng độc lập theo lượt. `rc10_v2` ép bão hòa và kiểm tra điều kiện thử lại. |
| SYNC_V2_BATCH_FAILED, SYNC_V2_TRANSFER_ERROR, SYNC_V2_PARTIAL, SYNC_V2_FAILED, SYNC_V2_CANCELLED, SYNC_PHONE_IMPORTED | `src/history_sync/v2.rs`, `src/history_sync.rs` | Tách nguyên nhân và kết quả. `rc10_v2` kiểm tra giao dịch cuối và tên sự kiện. |
| SYNC_MAPPING_CONFLICT và số hội thoại trên GUI | `src/history_sync.rs`, `src/store.rs`, `src/gui/worker.rs`, `src/gui.rs` | `rc10_store` kiểm tra loại hội thoại, rollback và hai số đếm. Hai số đếm chỉ hiển thị trên GUI. |
| NETWORK_DISCONNECTED, NETWORK_RECONNECTED, RECONNECT_SCHEDULED, RESUME | `src/socket.rs` ActiveConnGuard và vòng lặp reconnect, `src/gui.rs` resume | Chỉ socket active, bao gồm xác thực đầu phiên. Network resume là tín hiệu ứng dụng, không xác nhận chu kỳ ngủ toàn hệ thống. WebSocket ownership regression. |
| sync_v2_batch và các span con | `src/history_sync.rs`, `import_sync_v2_message_phases` | Network/body, decode, biến đổi và persist, hydrate. Coverage bằng Sync regression offline. |
| thread_cache_write | `src/chat.rs`, `save_threads_cache_for` | Wall time snapshot atomic và số hội thoại, không chứa tên hoặc đường dẫn. |
| history_snapshot, sqlite_begin_immediate, sqlite_commit, sqlite_rollback | `src/store.rs`, `persist_threads_in_transaction` | Transaction snapshot và số insert mới. Child span ghi commit/rollback. SQLite rollback regression trong `tests`. |
| wasm_compile, wasm_instantiate, AGGREGATE.wasm_calls | `src/zproto_host.rs`, `ZprotoHost::load_from_bytes` và `with` | Compile trên cache miss với số byte module, instantiate và aggregate wall time của lời gọi giữ lock. Không đo đợi khóa. |
| AGGREGATE.image_stages | `gui/theme.rs::paint_user_avatar` → `gui/worker.rs::read_texture_cache` và FetchStickerImage → `gui.rs::push_pending_texture_upload` | So sánh yêu cầu, cache, mạng, lỗi, số ảnh bị loại và tải lên theo loại. Chạy `avatar_demand_tests` khi có eviction. Không suy số người hay số ảnh thực sự hiện trên màn hình. |
| AGGREGATE.gui_updates, drain, texture_uploads, frame buckets | `src/gui.rs` `update`, `check_events`, `upload_decoded_texture` | Callback wall time, đếm event, budget hits, ước tính RGBA đã tải, tổng kích thước LRU, ngân sách và eviction. Fixture GUI độc lập, không đo VRAM. |
| RESOURCE_SAMPLE, media_cleanup | `src/lifecycle_diagnostics.rs` → `thread_count`, `process_counters`, `src/codec_process.rs` → `MediaChild`, `src/media.rs` → `finish_codec_shutdown` | PSS của chính tiến trình, số supervisor streaming và chỗ giữ child media. `owned_media_regressions` kiểm tra hủy chuyển mã, chặn spawn muộn, log không có đường dẫn và số child sau thoát. `codec_lifecycle_regressions` kiểm tra pipe streaming. |
| STARTUP_BEGIN.environment.platform.primary_adapter_vendor, FIRST_WINDOW_VISIBLE.window | `src/lifecycle_diagnostics.rs` → `primary_adapter_vendor`, `first_window` và `src/gui.rs` → `update` | Hãng adapter màn hình chính, API và phiên bản GL từ glow, scale gốc của viewport. Đối chiếu Standard trên desktop với HARDWARE.json. Không quy hoạt động cho GPU cụ thể. |
| PANIC_OBSERVED, GUI_EXIT_ERROR, CRASH_DETECTED, ABNORMAL_TERMINATION, LOG_RECREATED, LOG_LIMIT_REACHED, ANOMALY | `src/main.rs`, `src/lifecycle_diagnostics.rs` | Fixed enum, ký hiệu bounded tail, cap và batch. Test phân loại lỗi GUI và panic, lỗi lưu trữ, phục hồi, cap và dữ liệu giả nhạy cảm. |
| NETWORK_AUTHENTICATION_REFUSED, NETWORK_ACCESS_REFUSED, NETWORK_BACKOFF_REQUESTED, ws_outbound_queued | `src/session.rs`, `src/socket.rs` | Quyết định mạng nền theo thế hệ phiên và độ sâu hàng đợi gửi active. Fixture HTTP/WebSocket loopback xác minh từ chối, cooldown, resume và cursor. |

Instrumentation chưa có trong bảng cần được kiểm chứng trước khi thêm. Ưu tiên cache tin/ảnh ngoài LRU texture, media theo phiên, độ phủ cây tiến trình, SQLite contention và các phép đo resource theo từng trạng thái.

## Kiểm tra dữ liệu nhóm

`GROUP_ROSTER` đi qua `src/gui/worker.rs::load_group_roster` → `src/gui.rs::GroupMembersLoaded` → `src/chat/roster.rs::Thread::apply_roster` và `SidebarPresentation::member_summary`. So sánh `input.list_entries`, `map_entries`, `sample_entries` với `returned` rồi `loaded`. Số trước lọc có thể gồm mục trùng và không hợp lệ. `used_map_fallback=true` phản ánh cách bổ sung của bản cũ. Danh sách một phần có thể hợp lệ theo quyền xem cộng đồng. Các số bằng nhau không chứng minh hai tập ID giống nhau. Với `count_mismatch`, kiểm tra cả hai nhãn ở `src/gui/workspace.rs`. Với `loaded_exceeds_total`, kiểm tra chuẩn hóa memVerList, memberVerMap và topMember ở GroupRoster::parse. Với stale, kiểm tra Requests::owns, epoch và roster_revision. Dùng build_commit của **chính hàng đó** để mở mã và chạy `rc10_group_members`, `rc10_correctness_log` tại commit tương ứng. Chỉ liên kết id trong cùng session_id. Khi build modified hoặc unavailable, cần đối chiếu bản vá hoặc build lại từ checkout sạch.

## FUNCTIONAL_CHECK

Tra tại `git show <build_commit>:<path>` của đúng hàng. Dùng `git grep -n 'Check::' <build_commit> -- src` để tìm các chỗ gọi và đối chiếu enum ở `src/lifecycle_diagnostics/correctness.rs`. Luôn xem cả trạng thái source của build. Không phục dựng ID nghiệp vụ từ số thao tác.

| check | Ranh giới mã nguồn | Điều cần xác minh |
| --- | --- | --- |
| batch_kind, batch_owner, mobile_write | `src/store.rs::persist_mobile_batch` | Va chạm direct/group, tin thuộc hội thoại khác, số đã xử lý và số dòng mới sau khi giao dịch kết thúc. Xem sqlite_commit và sqlite_rollback. |
| hydration_kind | `src/store.rs::merge_stored_metadata` | Snapshot SQLite xung đột với phân loại đang hoạt động và bị chặn. Không dùng ID để suy đoán loại. |
| inbox_order | `src/gui/workspace.rs`, chỗ dựng lại thread_list_cache | Kiểm tra pin trước, thời gian hoạt động giảm dần rồi loại chỉ có danh sách. Chỉ dùng khóa đã tính ở lần công bố đầu sau khi xóa cache, khi ô tìm kiếm trống. Không chạy khi đọc cache hay khi vẽ từng hàng. |
| server_identity | `src/chat.rs::MessageIdentityIndex::insert`, merge_thread_into | Sau thêm hoặc hợp nhất có hơn một ứng viên cho khóa server. Tối đa một hàng mỗi lần hợp nhất có mơ hồ. Không kết luận trùng dựa vào nội dung, thời điểm hay client ID. |
| send_result, seen_receipt | `src/chat.rs::merge_sent_message`, apply_seen_receipt và `src/gui.rs::SendFailed` (gồm lỗi tải sticker GIF từ `src/gui/send_result.rs`, bỏ qua callback khác thế hệ tài khoản) | Thiếu ID server trên ACK là unknown, gửi lỗi là failed, seen thiếu mốc là unknown. Xem receipt_label trong src/message_model.rs và nhãn tin cuối trong src/gui/messages.rs. |
| popup_owner, popup_target, popup_dispatch | `src/gui/modals.rs::render_toast_overlay` | Chỉ phát khi loại popup sai phiên, đích không còn khớp hoặc bị khóa khi trả lời nhanh, hoặc lệnh trả lời nhanh không vào được hàng đợi. Không theo dõi mỗi frame. Vào hàng đợi chưa xác nhận đã gửi. |
| authorization_callback | `src/native_notifications.rs::AuthorizationState::finish` | Kết quả cấp quyền sai lượt hoặc thao tác thất bại. Không suy ra hệ điều hành đã hiển thị banner. |
| snapshot_persist, snapshot_hydrate | `src/history_sync.rs::persist_snapshot` | Phân biệt giao dịch SQLite và hydrate. Tin nhập trước đó từ điện thoại có thể đã tồn tại. |
| snapshot_write | `src/chat.rs::try_save_threads_cache_for` | Lỗi snapshot JSON nguyên tử. Xem parent của thread_cache_write và cảnh báo hoàn tất. |
| sync_result, sync_callback, sync_coverage | `src/gui/worker.rs::SyncPhoneMessages`, `src/gui.rs::PhoneSyncFinished` | Đối chiếu thêm mới, nhập điện thoại, callback sai epoch và số hội thoại có tin. Phạm vi của mỗi số trong RUNTIME_LOG_SPEC.md. |
| v2_completion | `src/history_sync/v2.rs::V2Progress::result` | Từ chối báo hoàn tất khi còn công việc hoặc thiếu metadata. |

Hồi quy tổng hợp gồm `rc10_functional`, `rc10_cache_failure`, `rc10_correctness_log`, `rc10_store`, `rc10_v2` và `message_identity_integration`. Không có đối chiếu toàn bộ lịch sử, theo dõi nội dung hay xác nhận đọc từ phía người nhận.

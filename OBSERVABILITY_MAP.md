# Ánh xạ instrumentation của Nhevio

Các chuỗi event và operation là API báo cáo. Duy trì bảng khi đổi hook hoặc đổi đơn vị. [Schema và cách dùng](RUNTIME_LOG_SPEC.md)

| Event hoặc metric | Nguồn | Phạm vi và regression |
| --- | --- | --- |
| STARTUP_BEGIN, SHUTDOWN_BEGIN, SHUTDOWN_COMPLETE | `src/main.rs`, `src/lifecycle_diagnostics.rs` | Sau khi lấy khóa hồ sơ, sau khi GUI trở về và sau cleanup. `nhevio_diagnostics_regressions` kiểm tra append và kết thúc. |
| FIRST_WINDOW_VISIBLE, APPLICATION_READY, WINDOW_MINIMIZED, WINDOW_RESTORED, TRAY_ENTER, TRAY_EXIT, IDLE_BEGIN, IDLE_END | `src/gui.rs`, eframe `App::update`, Windows tray handlers | Mốc GUI và trạng thái viewport, không dùng dữ liệu thao tác. TestKit đo cửa sổ từ ngoài và dùng hồ sơ riêng. |
| LOGIN_BEGIN, LOGIN_COMPLETE, LOGIN_FAILED | `src/gui/worker.rs`, `src/gui.rs` | Bắt đầu yêu cầu QR hoặc mật khẩu và kết quả GUI. Không nhận credential, QR hoặc lỗi thô. |
| SYNC_REQUESTED, SYNC_FALLBACK, phone_sync | `src/history_sync.rs`, `src/gui/worker.rs` | Chọn tuyến sync điện thoại, duration end-to-end và số mục nhập nếu thành công. Sync regression offline. |
| NETWORK_DISCONNECTED, NETWORK_RECONNECTED, RECONNECT_SCHEDULED, RESUME | `src/socket.rs` ActiveConnGuard và vòng lặp reconnect, `src/gui.rs` resume | Chỉ socket active, bao gồm xác thực đầu phiên. Network resume là tín hiệu ứng dụng, không xác nhận chu kỳ ngủ toàn hệ thống. WebSocket ownership regression. |
| sync_v2_batch và các span con | `src/history_sync.rs`, `import_sync_v2_message_phases` | Network/body, decode, biến đổi và persist, hydrate. Coverage bằng Sync regression offline. |
| thread_cache_write | `src/chat.rs`, `save_threads_cache_for` | Wall time snapshot atomic và số hội thoại, không chứa tên hoặc đường dẫn. |
| history_snapshot, sqlite_begin_immediate, sqlite_commit, sqlite_rollback | `src/store.rs`, `persist_threads_in_transaction` | Transaction snapshot và số insert mới. Child span ghi commit/rollback. SQLite rollback regression trong `tests`. |
| wasm_compile, wasm_instantiate, AGGREGATE.wasm_calls | `src/zproto_host.rs`, `ZprotoHost::load_from_bytes` và `with` | Compile trên cache miss với số byte module, instantiate và aggregate wall time của lời gọi giữ lock. Không đo đợi khóa. |
| AGGREGATE.gui_updates, drain, texture_uploads, frame buckets | `src/gui.rs` `update`, `check_events`, `upload_decoded_texture` | Callback wall time, đếm event, budget hits, ước tính RGBA đã tải, tổng kích thước LRU, ngân sách và eviction. Fixture GUI độc lập, không đo VRAM. |
| RESOURCE_SAMPLE, media_cleanup | `src/lifecycle_diagnostics.rs` → `thread_count`, `process_counters`, `src/codec_process.rs` → `MediaChild`, `src/media.rs` → `finish_codec_shutdown` | PSS của chính tiến trình, số supervisor streaming và chỗ giữ child media. `owned_media_regressions` kiểm tra hủy chuyển mã, chặn spawn muộn, log không có đường dẫn và số child sau thoát. `codec_lifecycle_regressions` kiểm tra pipe streaming. |
| STARTUP_BEGIN.environment.platform.primary_adapter_vendor, FIRST_WINDOW_VISIBLE.window | `src/lifecycle_diagnostics.rs` → `primary_adapter_vendor`, `first_window` và `src/gui.rs` → `update` | Hãng adapter màn hình chính, API và phiên bản GL từ glow, scale gốc của viewport. Đối chiếu Standard trên desktop với HARDWARE.json. Không quy hoạt động cho GPU cụ thể. |
| PANIC_OBSERVED, GUI_EXIT_ERROR, CRASH_DETECTED, ABNORMAL_TERMINATION, LOG_RECREATED, LOG_LIMIT_REACHED, ANOMALY | `src/main.rs`, `src/lifecycle_diagnostics.rs` | Fixed enum, ký hiệu bounded tail, cap và batch. Test phân loại lỗi GUI và panic, lỗi lưu trữ, phục hồi, cap và dữ liệu giả nhạy cảm. |
| NETWORK_AUTHENTICATION_REFUSED, NETWORK_ACCESS_REFUSED, NETWORK_BACKOFF_REQUESTED, ws_outbound_queued | `src/session.rs`, `src/socket.rs` | Quyết định mạng nền theo thế hệ phiên và độ sâu hàng đợi gửi active. Fixture HTTP/WebSocket loopback xác minh từ chối, cooldown, resume và cursor. |

Instrumentation chưa có trong bảng cần được kiểm chứng trước khi thêm. Ưu tiên cache tin/ảnh ngoài LRU texture, media theo phiên, độ phủ cây tiến trình, SQLite contention và các phép đo resource theo từng trạng thái.

//! Regression tests for native PC WebSocket queue cursors and Sync V2 payload/dedup rules.
//!
//! Uses only synthetic identifiers and offline payloads (no network, no real user data).

use serde_json::json;
use zalo_rust::chat::{extract_mobile_sync_controls, MobileSyncControlEvent, MobileSyncV1Status};
use zalo_rust::history_sync::{
    clear_pending_sync_v2_batches, drain_pending_sync_v2_batches, enqueue_pending_sync_v2_batch,
    mark_stale_sync_v2_disposed, pending_sync_v2_batch_count, pending_sync_v2_last_elapsed_secs,
    remove_sync_v2_session,
};
use zalo_rust::socket::{extract_queue_cursor, pull_frame_with_cursor, CMD_CTRL_PULL_CTRL};
use zalo_rust::store::{persist_threads, MessageStore, StoredMessage};
use zalo_rust::zproto_host::ZprotoHost;

#[tokio::test]
async fn manual_sync_waits_for_startup_and_redundant_refresh_is_coalesced() {
    use zalo_rust::history_sync::{SyncQueue, SyncReservation};
    let queue = SyncQueue::default();
    let background = queue.reserve(false).unwrap();
    assert!(queue.reserve(false).is_none());
    let Some(SyncReservation::Waiting(waiting)) = queue.reserve(true) else {
        panic!("manual sync must be retained");
    };
    let task = tokio::spawn(waiting.acquire_owned());
    tokio::task::yield_now().await;
    assert!(!task.is_finished());
    drop(background);
    let permit = tokio::time::timeout(std::time::Duration::from_secs(2), task)
        .await.unwrap().unwrap().unwrap();
    assert!(queue.reserve(false).is_none());
    drop(permit);
    assert!(matches!(queue.reserve(true), Some(SyncReservation::Ready(_))));
}

fn phone_row(id: usize) -> StoredMessage {
    StoredMessage {
        msg_id: format!("msg-{id}"),
        thread_id: "user-1".into(),
        sender_id: "user-1".into(),
        sender_name: "User A".into(),
        text: format!("Fixture {id}"),
        msg_type: "webchat".into(),
        ts: 1_790_000_000_000 + id as i64,
        is_outgoing: false,
        raw_json: String::new(),
    }
}

#[test]
fn refresh_after_phone_import_discovers_direct_chat_without_counting_old_rows_again() {
    use zalo_rust::{chat::Thread, history_sync::persist_sync_snapshot};
    let mut db = MessageStore::open(":memory:").unwrap();
    let contact = Thread { id: "user-1".into(), ..Default::default() };
    let rows: Vec<_> = (1..=102).map(phone_row).collect();
    assert_eq!(db.persist_mobile_batch(&contact, &rows, None).unwrap(), 102);
    assert_eq!(db.persist_mobile_batch(&contact, &rows, None).unwrap(), 0);
    for _ in 0..3 {
        let mut snapshot = vec![Thread {
            id: "group_555".into(),
            is_group: true,
            ..Default::default()
        }];
        assert_eq!(persist_sync_snapshot(&mut db, &mut snapshot).unwrap(), 0);
        let direct = snapshot.iter().find(|t| t.id == "user-1").unwrap();
        assert!(!direct.is_group);
        assert_eq!(direct.messages.len(), 100);
        assert_eq!(direct.messages.last().unwrap().text, "Fixture 102");
        assert_eq!(db.count_messages("user-1").unwrap(), 102);
    }
}

#[test]
fn mixed_phone_batch_rolls_back_before_publication() {
    let mut db = MessageStore::open(":memory:").unwrap();
    let contact = zalo_rust::chat::Thread { id: "user-1".into(), ..Default::default() };
    let mut other = phone_row(2);
    other.thread_id = "user-2".into();
    assert!(db.persist_mobile_batch(&contact, &[phone_row(1), other], None).is_err());
    assert_eq!(db.count_messages("user-1").unwrap(), 0);
    assert!(db.all_threads().unwrap().is_empty());
}

#[test]
fn matched_v1_minus_one_is_not_a_timeout_or_a_user_rejection() {
    let controls = extract_mobile_sync_controls(&json!({
        "controls": [{"act_type": "syncmsgmb", "act": "transfer_error",
            "data": {"pc_name": "Test PC", "public_key": "test-key", "error_code": -1}}]
    }));
    assert!(matches!(controls.as_slice(), [MobileSyncControlEvent::SyncV1Status {
        status: MobileSyncV1Status::Failed(-1), ..
    }]));
}

#[test]
fn cloud_activity_does_not_mask_a_phone_error() {
    use zalo_rust::gui::phone_sync_completion_message as summary;
    let failed = Err("Lỗi đồng bộ V1 (mã -1)".to_owned());
    let note = summary(22, 3, false, None, Some(&failed), &[]);
    assert!(note.contains("chưa đầy đủ"));
    assert!(note.contains("22 tin") && note.contains("mã -1"));
    assert!(!note.contains("hoàn tất"));
    assert!(!summary(0, 0, false, None, Some(&failed), &[]).contains("hoàn tất"));
    let automatic = summary(4, 2, false, None, None, &[]);
    assert!(!automatic.contains("điện thoại"));
    assert!(!automatic.contains("hoàn tất"));
    let success = summary(7, 2, false, None, Some(&Ok(5)), &[]);
    assert!(success.contains("5 tin") && !success.contains("chưa"));
    assert!(summary(0, 0, true, None, None, &[]).starts_with("Đã dừng"));
}

#[test]
fn zproto_host_rejects_different_invalid_bytes_after_loading_a_module() {
    let wasm = [
        b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0".as_slice(),
        b"\x03\x03\x02\0\0\x05\x03\x01\0\x01",
        b"\x07\x36\x03\x06memory\x02\0",
        b"\x13__wbindgen_export_2\0\0\x13__wbindgen_export_1\0\x01",
        b"\x0a\x07\x02\x02\0\x0b\x02\0\x0b",
    ]
    .concat();
    assert!(ZprotoHost::load_from_bytes(&wasm).is_ok());
    assert!(ZprotoHost::load_from_bytes(b"invalid wasm").is_err());
    assert!(ZprotoHost::load_from_bytes(&wasm).is_ok());
}

#[test]
fn photo_original_survives_history_hydration_and_persistence() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let thread_id = "1000000000000000001";
    let original = "https://example.invalid/original.jpg";
    store.upsert_message(&StoredMessage {
        msg_id: "1000000000000000002".into(),
        thread_id: thread_id.into(),
        sender_id: thread_id.into(),
        sender_name: "User A".into(),
        text: "[Hình ảnh]".into(),
        msg_type: "chat.photo".into(),
        ts: 1700000000000,
        is_outgoing: false,
        raw_json: json!({
            "link_thumb": "https://example.invalid/thumb.jpg",
            "link_url": "https://example.invalid/full.jpg",
            "photo_original_url": original
        }).to_string(),
    }).unwrap();
    let mut threads = vec![zalo_rust::chat::Thread {
        id: thread_id.into(),
        ..Default::default()
    }];
    store.hydrate_threads(&mut threads, 10).unwrap();
    assert_eq!(threads[0].messages[0].photo_original_url.as_deref(), Some(original));

    let mut copy = MessageStore::open(":memory:").unwrap();
    persist_threads(&mut copy, &threads).unwrap();
    let messages = copy.messages_for(thread_id, 10).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&messages[0].raw_json).unwrap();
    assert_eq!(raw["photo_original_url"], original);
}

#[test]
fn v1_transfer_error_distinguishes_phone_status_from_failure() {
    let payload = json!({
        "controls": [
            { "act_type": "syncmsgmb", "act": "transfer_error",
              "data": { "pc_name": "Test PC", "public_key": "test-key", "status": 1 } },
            { "act_type": "transfer_msg", "act": "transfer_error",
              "data": { "pc_name": "Test PC", "public_key": "test-key", "status": "2", "error_code": 0 } },
            { "act_type": "syncmsgmb", "act": "transfer_error",
              "data": { "pc_name": "Test PC", "public_key": "test-key", "error_code": "400" } },
            { "act_type": "syncmsgmb", "act": "transfer_error",
              "data": { "pc_name": "Test PC", "error_code": 400 } },
            { "act_type": "syncmsgmb", "act": "transfer_error",
              "data": { "pc_name": "Test PC", "public_key": "test-key", "error_code": 0 } }
        ]
    });

    let event = |status| MobileSyncControlEvent::SyncV1Status {
        pc_name: "Test PC".to_owned(),
        public_key: "test-key".to_owned(),
        status,
    };
    assert_eq!(
        extract_mobile_sync_controls(&payload),
        [
            event(MobileSyncV1Status::Active),
            event(MobileSyncV1Status::Idle),
            event(MobileSyncV1Status::Failed(400)),
        ]
    );
}

#[test]
fn extract_queue_cursor_reads_highest_control_action_id_when_last_action_id_absent() {
    let payload = json!({
        "data": {
            "controls": [
                { "actionId": "1000000000101", "content": { "act": "transfer_status" } },
                { "actionId": "1000000000250", "content": { "act": "upload_batch" } },
                { "actionId": "1000000000199", "content": { "act": "upload_batch" } }
            ]
        }
    });
    let cursor = extract_queue_cursor(CMD_CTRL_PULL_CTRL, 1, &payload);
    assert_eq!(cursor, Some(json!("1000000000250")));
}

#[test]
fn extract_queue_cursor_prefers_explicit_last_action_id_over_controls() {
    let payload = json!({
        "data": {
            "lastActionId": "1000000000999",
            "controls": [
                { "actionId": "1000000000250" }
            ]
        }
    });
    let cursor = extract_queue_cursor(CMD_CTRL_PULL_CTRL, 1, &payload);
    assert_eq!(cursor, Some(json!("1000000000999")));
}

#[test]
fn pull_frame_with_cursor_sets_first_false_when_resuming_after_reconnect() {
    let initial = pull_frame_with_cursor(CMD_CTRL_PULL_CTRL, 1, "req_0", None);
    let initial_body: serde_json::Value = serde_json::from_slice(&initial[4..]).unwrap();
    assert_eq!(initial_body["first"], json!(true));
    assert_eq!(initial_body["lastId"], json!(1));

    let cursor = json!("1000000000250");
    let resumed = pull_frame_with_cursor(CMD_CTRL_PULL_CTRL, 1, "req_1", Some(&cursor));
    let resumed_body: serde_json::Value = serde_json::from_slice(&resumed[4..]).unwrap();
    assert_eq!(resumed_body["first"], json!(false));
    assert_eq!(resumed_body["lastId"], json!("1000000000250"));
}

#[test]
fn mark_stale_sync_v2_disposed_fires_once_per_outdated_session() {
    let sid = "synthetic_stale_session_0001";
    assert!(mark_stale_sync_v2_disposed(sid));
    assert!(!mark_stale_sync_v2_disposed(sid));
    assert!(!mark_stale_sync_v2_disposed(sid));
}

#[test]
fn pending_sync_v2_batches_queue_dedup_and_drain_in_order() {
    let sid = "synthetic_pending_order_0001";
    clear_pending_sync_v2_batches(Some(sid));
    assert_eq!(
        enqueue_pending_sync_v2_batch(sid, "https://example.invalid/batch/1", false),
        1
    );
    assert_eq!(
        enqueue_pending_sync_v2_batch(sid, "https://example.invalid/batch/2", false),
        2
    );
    assert_eq!(
        enqueue_pending_sync_v2_batch(sid, "https://example.invalid/batch/2", true),
        2
    );
    assert_eq!(pending_sync_v2_batch_count(sid), 2);
    assert!(pending_sync_v2_last_elapsed_secs().is_some());

    let drained = drain_pending_sync_v2_batches(sid);
    assert_eq!(
        drained,
        vec![
            ("https://example.invalid/batch/1".to_string(), false),
            ("https://example.invalid/batch/2".to_string(), true),
        ]
    );
    assert_eq!(pending_sync_v2_batch_count(sid), 0);
    assert!(pending_sync_v2_last_elapsed_secs().is_none());
}

#[test]
fn remove_sync_v2_session_clears_pending_batches_only_for_that_session() {
    let sid_a = "synthetic_pending_clear_a";
    let sid_b = "synthetic_pending_clear_b";
    clear_pending_sync_v2_batches(Some(sid_a));
    clear_pending_sync_v2_batches(Some(sid_b));

    assert_eq!(
        enqueue_pending_sync_v2_batch(sid_a, "https://example.invalid/a/1", false),
        1
    );
    assert_eq!(
        enqueue_pending_sync_v2_batch(sid_b, "https://example.invalid/b/1", false),
        1
    );

    remove_sync_v2_session(sid_a);
    assert_eq!(pending_sync_v2_batch_count(sid_a), 0);
    assert_eq!(pending_sync_v2_batch_count(sid_b), 1);

    let drained_b = drain_pending_sync_v2_batches(sid_b);
    assert_eq!(
        drained_b,
        vec![("https://example.invalid/b/1".to_string(), false)]
    );
    assert_eq!(pending_sync_v2_batch_count(sid_b), 0);
}

#[test]
fn v1_redelivery_retries_failed_import_and_suppresses_completed_packages() {
    use zalo_rust::history_sync::BackupRegistry;
    let registry = BackupRegistry::default();
    let url = "https://example.invalid/synthetic";
    assert!(registry.reserve("   ").is_none());
    let startup = registry.reserve(url).unwrap();
    assert!(registry.reserve(&format!(" {url} ")).is_none());
    drop(startup);
    let retry = registry.reserve(url).unwrap();
    assert!(registry.reserve(url).is_none());
    retry.commit();
    assert!(registry.reserve(url).is_none());
}

#[test]
fn v1_account_reset_invalidates_old_reservations_and_completed_packages() {
    use zalo_rust::history_sync::BackupRegistry;
    let registry = BackupRegistry::default();
    let old = registry.reserve("same").unwrap();
    registry.reserve("done").unwrap().commit();
    registry.reset();
    let new = registry.reserve("same").unwrap();
    old.commit();
    assert!(registry.reserve("same").is_none());
    drop(new);
    assert!(registry.reserve("same").is_some());
    assert!(registry.reserve("done").is_some());
}

#[test]
fn v1_completion_eviction_preserves_inflight_and_recent_deliveries() {
    use zalo_rust::history_sync::BackupRegistry;
    let registry = BackupRegistry::default();
    let pending = registry.reserve("pending").unwrap();
    for i in 0..257 {
        registry.reserve(&i.to_string()).unwrap().commit();
    }
    assert!(registry.reserve("pending").is_none());
    assert!(registry.reserve("0").is_some());
    assert!(registry.reserve("1").is_none());
    assert!(registry.reserve("256").is_none());
    drop(pending);
}

#[test]
fn manual_v1_has_one_terminal_error_even_after_replay_and_retry() {
    use zalo_rust::history_sync::{V1Progress, V1Request};

    let errors = extract_mobile_sync_controls(&json!({"controls":[
        {"act_type":"syncmsgmb","act":"transfer_error",
         "data":{"pc_name":"fixture","public_key":"key","error_code":-1}},
        {"content":{"act_type":"transfer_msg","act":"transfer_error",
         "data":json!({"pc_name":"fixture","public_key":"key","error_code":"-1"}).to_string()}}
    ]}));
    assert_eq!(errors.len(), 2);
    let request = V1Request::new();
    let worker = request.control();
    assert!(!worker.transfer_error(&errors[0], "other", "key"));
    assert!(!worker.transfer_error(&errors[0], "fixture", "other"));
    assert!(worker.transfer_error(&errors[0], "fixture", "key"));
    assert!(!worker.transfer_error(&errors[1], "fixture", "key"));
    assert!(!worker.advance(V1Progress::Confirmed));
    assert!(!worker.advance(V1Progress::Importing));
    assert_eq!(request.progress(), V1Progress::TransferFailed(-1));

    drop(request);
    let retry = V1Request::new();
    assert!(!worker.transfer_error(&errors[0], "fixture", "key"));
    assert_eq!(retry.progress(), V1Progress::Waiting);
    assert!(retry.control().transfer_error(&errors[1], "fixture", "key"));
}

#[test]
fn v1_startup_package_and_cancelled_download_do_not_complete_a_new_request() {
    use zalo_rust::history_sync::{BackupRegistry, V1Control, V1Progress, V1Request};
    let registry = BackupRegistry::default();
    let controls = extract_mobile_sync_controls(&json!({
        "act_type":"syncmsgmb","act":"syncmsg_info",
        "data":{"url":"https://example.invalid/archive","encrypted_key":"synthetic"}
    }));
    let [MobileSyncControlEvent::BackupReady { url, .. }] = controls.as_slice() else {
        panic!("missing package");
    };
    assert!(V1Control::capture().is_none());
    let first = V1Request::new();
    let late = first.control();
    let download = registry.reserve(url).unwrap();
    assert!(late.advance(V1Progress::Importing));
    drop(first);
    drop(download);
    let retry = V1Request::new();
    assert!(!late.advance(V1Progress::Imported(42)));
    assert!(!late.advance(V1Progress::PackageFailed("fixture".into(), 1)));
    assert_eq!(retry.progress(), V1Progress::Waiting);
    let worker = retry.control();
    let package = registry.reserve(url).unwrap();
    assert!(worker.advance(V1Progress::Confirmed));
    assert!(worker.advance(V1Progress::Importing));
    assert!(!worker.advance(V1Progress::TransferFailed(-1)));
    assert!(worker.advance(V1Progress::Imported(2)));
    package.commit();
    assert!(!worker.advance(V1Progress::Rejected));
    assert_eq!(retry.progress(), V1Progress::Imported(2));
}

#[test]
fn v1_feedback_ignores_late_v2_rejection_and_busy_is_not_confirmation() {
    use zalo_rust::history_sync::{V1Progress, V1Request};
    let events = extract_mobile_sync_controls(&json!({"controls":[
        {"act_type":"transfer_sync2","act":"transfer_status","data":{"status":6,"syncId":"old"}},
        {"act_type":"transfer_sync2","act":"user_confirm","data":{"user_action":0}},
        {"act_type":"syncmsgmb","act":"user_confirm","data":{"user_action":2}},
        {"act_type":"syncmsgmb","act":"user_confirm","data":{"user_action":0}}
    ]}));
    assert_eq!(events.len(), 4);
    let request = V1Request::new();
    let worker = request.control();
    for event in &events[..3] {
        worker.feedback(event);
        assert_eq!(request.progress(), V1Progress::Waiting);
    }
    worker.feedback(&events[3]);
    assert_eq!(request.progress(), V1Progress::Rejected);
    assert!(!worker.advance(V1Progress::Importing));
}

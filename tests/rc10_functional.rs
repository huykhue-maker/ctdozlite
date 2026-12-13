//! Synthetic mutation boundaries, no network or account.
use zalo_rust::{
    chat::{self, ChatMessage, Thread},
    message_model::DeliveryState,
};

#[test]
fn inbound_message_is_not_a_receipt_for_a_failed_send() {
    let mut thread = Thread {
        id: "test".into(),
        messages: vec![ChatMessage {
            id: "out_1".into(),
            is_outgoing: true,
            delivery: DeliveryState::Failed,
            ts: 10,
            ..Default::default()
        }],
        ..Default::default()
    };
    let incoming = Thread {
        id: "test".into(),
        messages: vec![ChatMessage {
            id: "11".into(),
            ts: 11,
            ..Default::default()
        }],
        ..Default::default()
    };
    chat::merge_thread_into(&mut thread, incoming, true);
    assert_eq!(thread.messages[0].delivery, DeliveryState::Failed);
}

use zalo_rust::lifecycle_diagnostics::{Check, Finding};
#[test]
fn receipts_require_a_cutoff_and_do_not_cover_failed_or_later_sends() {
    use DeliveryState::*;
    let mut thread = Thread::default();
    for (ts, delivery) in [
        (1700000000, ServerAccepted),
        (1700000001, Delivered),
        (1700000000, Failed),
        (0, Delivered),
    ] {
        thread.messages.push(ChatMessage {
            ts,
            is_outgoing: true,
            delivery,
            ..Default::default()
        });
    }
    thread.apply_seen_receipt(0);
    assert_eq!(thread.messages[0].delivery, ServerAccepted);
    thread.apply_seen_receipt(1700000000000);
    assert_eq!(
        thread
            .messages
            .iter()
            .map(|m| m.delivery)
            .collect::<Vec<_>>(),
        [Read, Delivered, Failed, Delivered]
    );
}

#[test]
fn repeated_imports_and_resident_subsets_are_not_violations() {
    assert_eq!(Check::batch(3, Some(0)), Finding::Reused);
    assert_eq!(Check::batch(3, Some(4)), Finding::CountMismatch);
    assert_eq!(Check::batch(3, None), Finding::Failed);
    assert_eq!(Check::coverage(Some(83), 2), Finding::Partial);
    assert_eq!(Check::coverage(Some(1), 2), Finding::Unknown);
    assert_eq!(Check::coverage(None, 0), Finding::Unknown);
    assert_eq!(Check::coverage(Some(0), 0), Finding::Consistent);
}

#[test]
fn pinned_and_activity_order_accept_equal_times() {
    use std::cmp::Reverse;
    let pinned = (false, Reverse(1), false);
    let recent = (true, Reverse(42), false);
    let old = (true, Reverse(3), false);
    assert!(Check::inbox_pair(pinned, recent) && Check::inbox_pair(recent, recent));
    assert!(!Check::inbox_pair(recent, pinned) && !Check::inbox_pair(old, recent));
}

#[test]
fn successful_v2_cannot_have_pending_work() {
    use zalo_rust::history_sync::{V2Phase, V2Progress};
    for (pending, in_flight, missing_metadata) in
        [(1, false, false), (0, true, false), (0, false, true)]
    {
        let status = V2Progress {
            phase: V2Phase::Complete,
            inserted: 3,
            pending,
            in_flight,
            missing_metadata,
        };
        assert!(status.result().is_err());
    }
}

#[test]
fn accepted_is_not_displayed_as_delivered() {
    use DeliveryState::*;
    assert_eq!(ServerAccepted.receipt_label(), Some("Đã gửi"));
    assert_eq!(Delivered.receipt_label(), Some("Đã nhận"));
    assert_eq!(Read.receipt_label(), Some("Đã xem"));
    for state in [Unknown, DeliveryUnknown, Pending, Failed] {
        assert_eq!(state.receipt_label(), None);
    }
}

#[test]
fn incoming_preview_does_not_acknowledge_pending_outgoing_messages() {
    let mut threads = vec![Thread {
        id: "sender-a".into(),
        messages: vec![ChatMessage {
            id: "out_1".into(),
            ts: 1,
            is_outgoing: true,
            delivery: DeliveryState::Pending,
            ..Default::default()
        }],
        ..Default::default()
    }];
    chat::merge_previews(
        &mut threads,
        &serde_json::json!({"data":{"msgs":[
            {"msgId":"2","uidFrom":"sender-a","idTo":"0","content":"synthetic","ts":5}
        ]}}),
    );
    assert_eq!(threads[0].messages.len(), 2);
    assert_eq!(threads[0].messages[0].delivery, DeliveryState::Pending);
}

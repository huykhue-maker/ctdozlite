//! Attempt ownership and fault injection with synthetic controls only.
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zalo_rust::chat::{extract_mobile_sync_controls, MobileSyncControlEvent as Control};
use zalo_rust::history_sync::{V1Progress, V1Request, V2Attempt, V2Phase};

#[test]
fn uncorrelated_confirmation_does_not_confirm_either_protocol() {
    let request = V1Request::new();
    let owner = V2Attempt::new("fixture");
    for protocol in ["syncmsgmb", "transfer_sync2"] {
        let events = extract_mobile_sync_controls(
            &json!({"act_type":protocol,"act":"user_confirm","data":{"user_action":1}}),
        );
        for event in events {
            request.control().feedback(&event);
            assert!(!owner.accept(&event));
        }
    }
    assert_eq!(request.progress(), V1Progress::Waiting);
    assert_eq!(owner.progress(Instant::now()).phase, V2Phase::Probing);
}

fn batch(owner: &V2Attempt, id: &str, url: &str, kind: u8, last: bool) -> bool {
    owner.accept(&Control::SyncV2Batch {
        sync_id: id.into(),
        url: url.into(),
        batch_type: kind,
        is_last: last,
    })
}
fn later() -> Instant {
    Instant::now() + Duration::from_secs(20)
}
fn operation() -> Arc<V2Attempt> {
    let owner = Arc::new(V2Attempt::new("fixture"));
    assert!(batch(&owner, "fixture", "meta", 2, false));
    let meta = owner.next().unwrap();
    assert!(meta.metadata());
    meta.finish(true);
    owner
}
fn error(last: bool) -> Control {
    extract_mobile_sync_controls(&json!({"act_type":"transfer_sync2","act":"upload_batch","data":{"syncId":"fixture","err":900,"isLast":last}})).remove(0)
}

#[test]
fn final_error_after_commit_is_partial_even_during_transaction() {
    for during in [true, false] {
        let a = operation();
        assert!(batch(&a, "fixture", "messages", 1, false));
        let job = a.next().unwrap();
        a.commit_chunk(|| {
            if during {
                assert!(a.accept(&error(true)));
            }
            Ok(7)
        })
        .unwrap();
        job.finish(true);
        if !during {
            assert!(a.accept(&error(true)));
        }
        assert!(!a.accept(&Control::SyncV2EmptyDone {
            sync_id: "fixture".into()
        }));
        let outcome = a.progress(later());
        assert_eq!(outcome.phase, V2Phase::Partial);
        assert_eq!(outcome.inserted, 7);
        assert!(outcome.result().is_err());
    }
}

#[test]
fn errors_cannot_be_overwritten_by_success_or_empty_marker() {
    for mode in 0..4 {
        let a = operation();
        assert!(batch(&a, "fixture", "final", 1, true));
        let job = a.next().unwrap();
        match mode {
            0 => {
                a.accept(&error(false));
                job.finish(true);
            }
            1 => {
                a.accept(&error(true));
                job.finish(true);
            }
            2 => job.finish(false),
            _ => drop(job),
        }
        a.accept(&Control::SyncV2EmptyDone {
            sync_id: "fixture".into(),
        });
        assert_eq!(a.progress(later()).phase, V2Phase::Failed);
    }
}

#[test]
fn sqlite_failure_in_final_batch_keeps_committed_rows() {
    let a = operation();
    batch(&a, "fixture", "final", 1, true);
    let job = a.next().unwrap();
    a.commit_chunk(|| Ok(256)).unwrap();
    assert!(a.commit_chunk(|| anyhow::bail!("fixture")).is_err());
    job.finish(false);
    let status = a.progress(later());
    assert_eq!(status.phase, V2Phase::Partial);
    assert_eq!(status.inserted, 256);
}

#[test]
fn late_guard_and_callback_cannot_change_new_owner() {
    let old = operation();
    batch(&old, "fixture", "same", 1, true);
    let guard = old.next().unwrap();
    old.cancel();
    let new = operation();
    batch(&new, "fixture", "same", 1, false);
    let job = new.next().unwrap();
    assert!(old.commit_chunk(|| panic!("stale write")).is_err());
    drop(guard);
    assert!(new.progress(later()).in_flight);
    assert!(new.next().is_none());
    job.finish(true);
    assert_eq!(new.progress(later()).phase, V2Phase::Receiving);
    assert_eq!(old.progress(later()).phase, V2Phase::Cancelled);
}

#[test]
fn queue_overflow_stops_before_eviction() {
    let a = Arc::new(V2Attempt::new("fixture"));
    for i in 0..512 {
        batch(&a, "fixture", &i.to_string(), 1, false);
    }
    batch(&a, "fixture", "0", 1, true);
    assert_eq!(a.progress(later()).phase, V2Phase::Receiving);
    batch(&a, "fixture", "512", 1, true);
    let p = a.progress(later());
    assert_eq!(p.phase, V2Phase::Failed);
    assert_eq!(p.pending, 512);
    assert!(a.next().is_none());
}

#[test]
fn active_tracking_is_not_reset_at_capacity() {
    let a = operation();
    for i in 1..2048 {
        batch(&a, "fixture", &i.to_string(), 1, false);
        let job = a.next().unwrap();
        a.commit_chunk(|| Ok(1)).unwrap();
        job.finish(true);
    }
    batch(&a, "fixture", "1", 1, false);
    assert!(a.next().is_none());
    batch(&a, "fixture", "2048", 1, true);
    let p = a.progress(later());
    assert_eq!(p.phase, V2Phase::Partial);
    assert_eq!(p.inserted, 2047);
    assert!(a.next().is_none());
}

#[test]
fn confirmation_and_completion_require_exact_id() {
    let a = V2Attempt::new("fixture");
    for id in ["", " ", "stale", " fixture"] {
        assert!(!a.accept(&Control::UserConfirmed {
            v2_id: Some(id.into())
        }));
        assert!(!a.accept(&Control::SyncV2EmptyDone { sync_id: id.into() }));
        assert!(!batch(&a, id, "x", 1, true));
    }
    assert_eq!(a.progress(later()).phase, V2Phase::Probing);
    assert!(a.accept(&Control::UserConfirmed {
        v2_id: Some("fixture".into())
    }));
    assert_eq!(a.progress(later()).phase, V2Phase::Confirmed);
    assert!(a.accept(&Control::SyncV2EmptyDone {
        sync_id: "fixture".into()
    }));
    assert_ne!(a.progress(Instant::now()).phase, V2Phase::Complete);
    assert_eq!(a.progress(later()).result(), Ok(0));
}

#[test]
fn missing_metadata_does_not_restart_an_explicit_transfer_error() {
    let a = V2Attempt::new("fixture");
    batch(&a, "fixture", "msg", 1, true);
    a.accept(&error(false));
    assert!(!a.progress(later()).missing_metadata);
}

#[test]
fn malformed_partition_or_message_cannot_disappear_from_valid_batch() {
    use zalo_rust::history_sync::parse_sync_chunk;
    let valid = [0x12, 3, 10, 1, b'a'];
    assert_eq!(parse_sync_chunk(&valid).unwrap().len(), 1);
    let invalids: &[&[u8]] = &[
        &[0x12, 1, 0x80],
        &[0x12, 6, 10, 1, b'b', 18, 1, 0x80],
        &[0x1a, 8, 1],
    ];
    let results: Vec<_> = invalids
        .iter()
        .map(|v| parse_sync_chunk(&[&valid[..], v].concat()).is_some())
        .collect();
    assert_eq!(results, [false; 3]);
}

#[test]
fn diagnostics_are_fixed_identifiers_only() {
    use zalo_rust::lifecycle_diagnostics::Event::*;
    for (event, code) in [
        (SyncV2BatchFailed, "V2_BATCH_FAILED"),
        (SyncV2QueueFull, "V2_QUEUE_FULL"),
        (SyncV2TrackingFull, "V2_TRACKING_FULL"),
        (SyncV2TransferError, "V2_TRANSFER_ERROR"),
        (SyncV2Partial, "V2_PARTIAL"),
        (SyncV2Failed, "V2_FAILED"),
        (SyncV2Cancelled, "V2_CANCELLED"),
        (SyncV2MetadataRetry, "V2_METADATA_RETRY"),
        (SyncV2StaleControl, "V2_STALE_CONTROL"),
        (SyncCursorHeld, "CURSOR_HELD"),
        (SyncMappingConflict, "MAPPING_CONFLICT"),
        (SyncRequestStopped, "REQUEST_STOPPED"),
        (SyncCorrelationMissing, "CORRELATION_MISSING"),
        (SyncHistoricalControlsSkipped, "HISTORICAL_CONTROLS_SKIPPED"),
    ] {
        assert_eq!(serde_json::to_value(event).unwrap(), format!("SYNC_{code}"));
    }
}

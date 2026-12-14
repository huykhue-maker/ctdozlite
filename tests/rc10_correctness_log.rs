//! Isolated writer exercise with synthetic metadata only.
use serde_json::{json, Value};
use zalo_rust::chat::{
    roster::{GroupRoster, Requests},
    Thread,
};
use zalo_rust::lifecycle_diagnostics::{self as log, RosterCheck};

fn fixture() -> (
    RosterCheck,
    zalo_rust::chat::roster::Ticket,
    zalo_rust::chat::roster::RosterInput,
) {
    let mut t = Thread {
        is_group: true,
        id: "PRIVATE_GROUP".into(),
        ..Default::default()
    };
    let ticket = Requests::default().begin(&t.id, 918273645, false).unwrap();
    let roster = GroupRoster::parse(&json!({
        "totalMember":83, "memVerList":["PRIVATE_1"],
        "topMember":[{"id":"PRIVATE", "displayName":"PRIVATE_NAME","avatar":"https://private.example/"}]
    })).unwrap();
    let input = roster.input;
    let phase = t.apply_roster(roster);
    (
        RosterCheck {
            reported: Some(83),
            returned: Some(1),
            prior: None,
            view: t.presentation.member_summary(phase),
        },
        ticket,
        input,
    )
}

fn rows(dir: &tempfile::TempDir) -> Vec<Value> {
    let data = std::fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
    assert!(
        !data.contains("PRIVATE")
            && !data.contains("private.example")
            && !data.contains("918273645")
    );
    data.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

#[test]
fn group_event_is_numeric_and_linked_to_build_without_account_or_payload() {
    let dir = tempfile::tempdir().unwrap();
    let (check, ticket, input) = fixture();
    log::start(dir.path());
    for _ in 0..5 {
        check.record_with_input(ticket, Some(input));
    }
    use zalo_rust::store::{MessageStore, StoredMessage};
    let mut db = MessageStore::open(":memory:").unwrap();
    let mut thread = Thread {
        id: "PRIVATE_THREAD".into(),
        ..Default::default()
    };
    let message = StoredMessage {
        thread_id: thread.id.clone(),
        msg_id: "PRIVATE_MESSAGE".into(),
        sender_id: "PRIVATE_SENDER".into(),
        sender_name: "PRIVATE_DISPLAY".into(),
        text: "PRIVATE_BODY".into(),
        raw_json: "PRIVATE_RAW".into(),
        msg_type: "webchat".into(),
        ts: 1,
        is_outgoing: false,
    };
    for i in 0..5 {
        assert_eq!(
            db.persist_mobile_batch(&thread, [&message], None).unwrap(),
            usize::from(i == 0)
        );
    }
    thread.is_group = true;
    for _ in 0..3 {
        assert!(db.persist_mobile_batch(&thread, [&message], None).is_err());
    }
    assert_eq!(db.count_messages(&thread.id).unwrap(), 1);
    log::finish(true);
    let values = rows(&dir);
    let found = |check: &str, finding: &str| {
        values.iter().any(|r| {
            r["event"] == "FUNCTIONAL_CHECK"
                && r["data"]["check"] == check
                && r["data"]["finding"] == finding
                && r["data"]["id"].is_u64()
                && r["build_commit"] == env!("NHEVIO_BUILD_SHA")
        })
    };
    assert!(found("mobile_write", "reused"));
    assert!(found("batch_kind", "conflict"));
    assert!(found("mobile_write", "failed"));
    assert!(!found("mobile_write", "count_mismatch"));
    let row = values
        .iter()
        .find(|r| r["event"] == "GROUP_ROSTER")
        .unwrap();
    assert!(row["build_commit"].is_string());
    let data = &row["data"];
    assert!(data["id"].is_u64() && data["elapsed_session_us"].is_u64());
    assert!(data["attempt_seq"].is_u64());
    assert_eq!(
        data,
        &json!({"id":data["id"],"elapsed_session_us":data["elapsed_session_us"], "attempt_seq":data["attempt_seq"],
        "input":{"list_entries":1,"map_entries":null,"sample_entries":1,"used_map_fallback":false},
        "reported":83,"returned":1,"prior":null,"total":83,"loaded":1,"displayed":83,
        "fetch":"partial","finding":"partial","coverage":"partial"})
    );
}

#[test]
#[ignore = "manual A/B exercise, run alone with --ignored --nocapture"]
fn measure_group_events() {
    use std::{hint::black_box, time::Instant};
    let dir = tempfile::tempdir().unwrap();
    let (check, ticket, input) = fixture();
    let producer = || {
        let start = Instant::now();
        for _ in 0..128 {
            black_box(check).record_with_input(black_box(ticket), Some(input));
        }
        start.elapsed().as_nanos()
    };
    let _ = producer();
    let off = producer();
    log::start(dir.path());
    let on = producer();
    let flush = Instant::now();
    log::finish(true);
    let drain = flush.elapsed().as_micros();
    let count = rows(&dir)
        .iter()
        .filter(|r| r["event"] == "GROUP_ROSTER")
        .count();
    let size = std::fs::metadata(dir.path().join("logs/NHEVIO_RUNTIME.md"))
        .unwrap()
        .len();
    println!("attempts=128 disabled_ns={off} enabled_ns={on} written={count} bytes={size} drain_us={drain}");
    assert!(count > 0 && count <= 128);
}

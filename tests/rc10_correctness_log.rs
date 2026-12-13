//! Isolated writer exercise with synthetic metadata only.
use serde_json::{json, Value};
use zalo_rust::chat::{
    roster::{GroupRoster, Requests},
    Thread,
};
use zalo_rust::lifecycle_diagnostics::{self as log, RosterCheck};

fn fixture() -> (RosterCheck, zalo_rust::chat::roster::Ticket) {
    let mut t = Thread {
        is_group: true,
        id: "PRIVATE_GROUP".into(),
        ..Default::default()
    };
    let ticket = Requests::default().begin(&t.id, 918273645, false).unwrap();
    let phase = t.apply_roster(GroupRoster::parse(&json!({
        "totalMember":83, "memVerList":["PRIVATE_1"],
        "topMember":[{"id":"PRIVATE", "displayName":"PRIVATE_NAME","avatar":"https://private.example/"}]
    })).unwrap());
    (
        RosterCheck {
            reported: Some(83),
            returned: Some(1),
            prior: None,
            view: t.presentation.member_summary(phase),
        },
        ticket,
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
    let (check, ticket) = fixture();
    log::start(dir.path());
    for _ in 0..5 {
        check.record(ticket);
    }
    log::finish(true);
    let values = rows(&dir);
    let row = values
        .iter()
        .find(|r| r["event"] == "GROUP_ROSTER")
        .unwrap();
    assert!(row["build_commit"].is_string());
    let data = &row["data"];
    assert!(data["id"].is_u64() && data["elapsed_session_us"].is_u64());
    assert_eq!(
        data,
        &json!({"id":data["id"],"elapsed_session_us":data["elapsed_session_us"],
        "reported":83,"returned":1,"prior":null,"total":83,"loaded":1,"displayed":83,
        "fetch":"partial","finding":"partial","coverage":"partial"})
    );
}

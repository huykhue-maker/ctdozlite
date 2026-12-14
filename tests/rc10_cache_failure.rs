//! Production smoke: one process, one logger. The synchronous semantic sink and
//! forced contention interleaving live in lifecycle_diagnostics::contention.
use zalo_rust::{chat, lifecycle_diagnostics as log};
#[test]
fn blocked_snapshot_is_distinct_from_a_successful_database_commit() {
    let dir = tempfile::tempdir().unwrap();
    let old = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    std::fs::write("accounts", b"synthetic").unwrap();
    log::start(dir.path());
    for _ in 0..4 {
        chat::save_threads_cache_for("12345", &[]);
    }
    log::finish(true);
    assert_eq!(log::status(), log::Status::Stopped);
    log::record(log::Event::Resume);
    std::env::set_current_dir(old).unwrap();
    let text = std::fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
    assert!(text.contains("thread_cache_write") && text.contains("\"ok\":false"));
    assert!(text.contains("\"check\":\"snapshot_write\""));
    let rows: Vec<serde_json::Value> = text
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let summary = &rows[rows.len() - 2]["data"];
    let spans: Vec<_> = rows
        .iter()
        .filter(|r| r["data"]["operation"] == "thread_cache_write" && r["data"]["ok"] == false)
        .collect();
    assert!(spans.iter().any(|span| rows.iter().any(|r| {
        r["data"]["check"] == "snapshot_write"
            && r["data"]["finding"] == "failed"
            && r["data"]["id"] == span["data"]["id"]
    })));
    assert_eq!(summary["failed_spans_by_subsystem"]["cache"], spans.len());
    let count = |name: &str| summary["admission"][name].as_u64().unwrap();
    assert_eq!(count("attempts"), 9);
    assert_eq!(
        count("attempts"),
        count("admitted")
            + count("rejected_full")
            + count("rejected_busy")
            + count("rejected_closed")
    );
    assert_eq!(
        summary["queue_drained"],
        count("admitted") - count("displaced")
    );
    assert_eq!(summary["storage"]["failed_writes"], 0);
    assert_eq!(summary["storage"]["flush_errors"], 0);
    assert_eq!(summary["storage"]["capped_rows"], 0);
    assert_eq!(rows.last().unwrap()["event"], "SHUTDOWN_COMPLETE");
}

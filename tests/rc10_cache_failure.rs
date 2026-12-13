//! This executable has one test and changes only its own working directory.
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
    std::env::set_current_dir(old).unwrap();
    let text = std::fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
    assert!(text.contains("thread_cache_write") && text.contains("\"ok\":false"));
    assert!(text.contains("\"check\":\"snapshot_write\""));
}

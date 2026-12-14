//! Synthetic controls with no active account. Each snapshot fixture runs in a
//! dedicated child because the production logger and cwd are process-wide.
use super::*;

#[test]
fn failed_snapshot_survives_primary_queue_contention() {
    const CHILD: &str = "NHEVIO_QUEUE_CONTENTION_CHILD";
    if let Ok(mode) = std::env::var(CHILD) {
        let profile = std::env::current_dir().unwrap();
        fs::write("accounts", b"synthetic").unwrap();
        // No competing reader. Exercise either a success control or forced
        // primary contention, then serialize all evidence exactly once.
        assert!(RUNTIME.set(Runtime::new(1)).is_ok());
        let rt = RUNTIME.get().unwrap();
        record(Event::StartupBegin);
        let guard = (mode == "forced_busy").then(|| rt.queue.lock().unwrap());
        crate::chat::save_threads_cache_for("12345", &[]);
        drop(guard);
        if mode == "synchronous_sink" {
            fs::remove_file("accounts").unwrap();
            crate::chat::save_threads_cache_for("12345", &[]);
        }
        assert!(rt.terminal.set(Event::ShutdownComplete).is_ok());
        rt.shutdown.store(true, Relaxed);
        writer(rt, LogFile::new(&profile, 128 * 1024));
        return;
    }

    for mode in ["synchronous_sink", "forced_busy"] {
        let dir = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "lifecycle_diagnostics::contention::failed_snapshot_survives_primary_queue_contention"])
            .env(CHILD, mode).env_remove("NHEVIO_RUNTIME_LOG")
            .current_dir(dir.path()).output().unwrap();
        assert!(child.status.success(), "{child:?}");
        let body = fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
        let rows: Vec<Value> = body
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        let findings: Vec<_> = rows
            .iter()
            .filter(|r| r["data"]["check"] == "snapshot_write")
            .collect();
        assert_eq!(
            findings.len(),
            1,
            "lost or duplicated snapshot_write finding"
        );
        let data = &findings[0]["data"];
        assert_eq!(data["finding"], "failed");
        assert!(data["id"].is_u64());
        assert!(rows
            .iter()
            .any(|r| r["data"]["operation"] == "thread_cache_write"
                && r["data"]["ok"] == false
                && r["data"]["id"] == data["id"]));
        let summary = &rows[rows.len() - 2]["data"];
        if mode == "synchronous_sink" {
            assert!(rows
                .iter()
                .any(|r| r["data"]["operation"] == "thread_cache_write"
                    && r["data"]["ok"] == true
                    && r["data"]["id"] != data["id"]));
            assert_eq!(summary["admission"]["via_reserve"], 0);
            assert_eq!(summary["admission"]["attempts"], 4);
            assert_eq!(summary["admission"]["admitted"], 4);
            assert_eq!(summary["queue_drained"], 4);
        } else {
            assert_eq!(summary["admission"]["via_reserve"], 2);
        }
        assert_eq!(summary["failed_spans_by_subsystem"]["cache"], 1);
    }
}

#[test]
fn failed_open_and_file_limit_have_different_recovery_counters() {
    let profile = tempfile::tempdir().unwrap();
    let blocked = profile.path().join("logs");
    fs::write(&blocked, b"synthetic-private").unwrap();
    let mut log = LogFile::new(profile.path(), 16 * 1024);
    assert!(log.event(1, Event::StartupBegin).is_err());
    assert_eq!(log.storage.failed_writes, 1);
    assert_eq!(log.storage.capped_rows, 0);
    fs::remove_file(blocked).unwrap();
    for _ in 0..100 {
        log.event(1, Event::Resume).unwrap();
    }
    assert!(log.storage.capped_rows > 0);
    assert_eq!(log.storage.capped_rows + log.storage.flushed_rows, 100);
    assert_eq!(log.storage.failed_writes, 1);
    fs::remove_file(&log.path).unwrap();
    log.event(1, Event::Resume).unwrap();
    assert!(!log.capped);
    assert_eq!(log.storage.capped_rows + log.storage.flushed_rows, 101);
    assert!(!fs::read_to_string(&log.path)
        .unwrap()
        .contains("synthetic-private"));
}

#[test]
fn late_writer_reports_expired_wait_and_failed_output_without_replay() {
    const CHILD: &str = "NHEVIO_TEST_DELAYED_WRITER";
    if std::env::var_os(CHILD).is_some() {
        let path = std::env::current_dir().unwrap();
        let blocked = path.join("logs");
        fs::write(&blocked, b"synthetic-private").unwrap();
        assert!(RUNTIME.set(Runtime::new(1)).is_ok());
        let rt = RUNTIME.get().unwrap();
        let mut log = LogFile::new(&path, 128 * 1024);
        assert!(log.event(rt.session, Event::StartupBegin).is_err());
        fs::remove_file(blocked).unwrap();
        record(Event::Resume);
        finish(true); // No writer has started yet, so the wait must expire.
        assert!(rt.timed_out.load(Relaxed));
        record(Event::LoginFailed);
        writer(rt, log);
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "lifecycle_diagnostics::contention::late_writer_reports_expired_wait_and_failed_output_without_replay"])
        .env(CHILD, "1").current_dir(dir.path()).output().unwrap();
    assert!(child.status.success(), "{child:?}");
    let body = fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
    assert!(!body.contains("synthetic-private"));
    let rows: Vec<Value> = body
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    assert!(rows
        .iter()
        .all(|row| row["event"] != "STARTUP_BEGIN" && row["event"] != "LOGIN_FAILED"));
    let summary = &rows[rows.len() - 2]["data"];
    assert_eq!(summary["admission"]["rejected_closed"], 1);
    assert_eq!(summary["storage"]["failed_writes"], 1);
    assert_eq!(summary["shutdown_wait_expired_at_snapshot"], true);
    assert_eq!(rows.last().unwrap()["event"], "SHUTDOWN_COMPLETE");
}

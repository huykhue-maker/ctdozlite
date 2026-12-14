use std::io::Write;
use zalo_rust::lifecycle_diagnostics::{Event, LogFile};

const PATH: &str = "logs/NHEVIO_RUNTIME.md";
const LIMIT: u64 = 16 * 1024;

fn records(body: &str) -> Vec<serde_json::Value> {
    body.lines()
        .filter_map(|line| {
            serde_json::from_str::<serde_json::Value>(line)
                .ok()
                .filter(|row| row.get("event").is_some())
        })
        .collect()
}

#[test]
fn creates_self_describing_log_and_appends_typed_rows() {
    let directory = tempfile::tempdir().unwrap();
    let mut log = LogFile::new(directory.path(), LIMIT);
    log.event(1, Event::StartupBegin).unwrap();
    log.event(1, Event::ReconnectScheduled).unwrap();
    let body = std::fs::read_to_string(directory.path().join(PATH)).unwrap();
    assert!(body.starts_with("# Nhevio Runtime Log"));
    for excluded in ["http://", "https://", "Nguyễn Huy Khuê", "huykhue-maker"] {
        assert!(!body.contains(excluded));
    }
    assert!(body.contains("Instructions for AI-assisted maintenance"));
    assert!(body.contains(env!("NHEVIO_BUILD_SHA")));
    assert!(
        body.contains(&format!(
            "/blob/{}/RUNTIME_LOG_SPEC.md",
            env!("NHEVIO_BUILD_SHA")
        )) || env!("NHEVIO_BUILD_SHA") == "unavailable"
    );
    let rows = records(&body);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["event"], "RECONNECT_SCHEDULED");
    assert_eq!(rows[1]["build_commit"], env!("NHEVIO_BUILD_SHA"));
    assert_eq!(rows[1]["product_version"], zalo_rust::branding::VERSION);
    assert_eq!(rows[1]["session_id"], "0000000000000001");
    assert!(rows[1]["data"].is_null());
    assert_eq!(rows[1].as_object().unwrap().len(), 7);
}

#[test]
fn capped_log_stops_growing_and_recreates_after_deletion() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(PATH);
    let mut log = LogFile::new(directory.path(), LIMIT);
    log.event(1, Event::StartupBegin).unwrap();
    for _ in 0..100 {
        log.event(1, Event::Resume).unwrap();
    }
    let before = std::fs::read_to_string(&path).unwrap();
    assert!(before.len() as u64 <= LIMIT);
    assert_eq!(before.matches("LOG_LIMIT_REACHED").count(), 1);
    LogFile::new(directory.path(), LIMIT)
        .event(2, Event::StartupBegin)
        .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    // A transient path error on startup must not allow another limit marker
    // when the first successful write of this session is a non-startup event.
    let blocked = directory.path().join("logs");
    let saved = directory.path().join("saved");
    std::fs::rename(&blocked, &saved).unwrap();
    std::fs::write(&blocked, b"synthetic").unwrap();
    let mut retry = LogFile::new(directory.path(), LIMIT);
    assert!(retry.event(3, Event::StartupBegin).is_err());
    std::fs::remove_file(&blocked).unwrap();
    std::fs::rename(&saved, &blocked).unwrap();
    retry.event(3, Event::Resume).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    std::fs::remove_file(&path).unwrap();
    log.event(1, Event::Resume).unwrap();
    let body = std::fs::read_to_string(path).unwrap();
    assert!(body.contains("LOG_RECREATED"));
    assert!(body.contains("RESUME"));
    assert!(body.starts_with("# Nhevio Runtime Log"));
}

#[test]
fn recovery_ignores_torn_row_and_separates_builds() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join(PATH);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{\"event\":\"STARTUP_BEGIN\",\"session_id\":\"ffffffffffffffff\",\"build_commit\":\"old\"}\n{\"hardware\":null}\n{\"event\":\"SHUTDOWN_COMPLETE\"}").unwrap();
    let mut log = LogFile::new(directory.path(), LIMIT);
    assert!(log.take_previous_unclean(2).unwrap());
    assert!(!log.take_previous_unclean(2).unwrap());
    log.event(2, Event::StartupBegin).unwrap();
    log.event(2, Event::ShutdownComplete).unwrap();
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("### Build changed"));
    assert_eq!(records(&body).last().unwrap()["event"], "SHUTDOWN_COMPLETE");
    std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(b"{\"hardware\":null}\n{torn")
        .unwrap();
    assert!(
        !LogFile::new(directory.path(), LIMIT)
            .take_previous_unclean(3)
            .unwrap()
    );
}

#[test]
fn refuses_directory_collision_and_recovers_when_fixed() {
    let directory = tempfile::tempdir().unwrap();
    let blocked = directory.path().join("logs");
    std::fs::write(&blocked, b"synthetic secret").unwrap();
    let mut log = LogFile::new(directory.path(), LIMIT);
    assert!(log.event(1, Event::StartupBegin).is_err());
    assert_eq!(std::fs::read(&blocked).unwrap(), b"synthetic secret");
    std::fs::remove_file(blocked).unwrap();
    log.event(1, Event::Resume).unwrap();
    assert!(
        !std::fs::read_to_string(directory.path().join(PATH))
            .unwrap()
            .contains("synthetic secret")
    );
}

#[cfg(feature = "lite")]
#[test]
fn lite_refuses_raw_tracing_even_with_environment_opt_in() {
    const FIXTURE: &str = "NHEVIO_TRACE_TEST_CHILD";
    if std::env::var_os(FIXTURE).is_some() {
        let fake = "synthetic-session-id";
        zalo_rust::call::trace_line("fixture", fake);
        zalo_rust::voip_log::line("fixture", fake);
        zalo_rust::reactions::trace_ws_payload(0, 0, &serde_json::json!({"reaction": fake}));
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "lite_refuses_raw_tracing_even_with_environment_opt_in",
        ])
        .current_dir(dir.path())
        .env(FIXTURE, "1")
        .env("ZALO_SENSITIVE_TRACE", "1")
        .env("ZALO_REACTION_TRACE", "1")
        .env("ZALO_VOIP_LOG", "fixture-media.log")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(dir.path().read_dir().unwrap().next().is_none());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("synthetic-session-id"));
}

#[test]
fn concurrent_producers_are_bounded_and_graceful_shutdown_drains() {
    use zalo_rust::lifecycle_diagnostics::{Operation, Span, finish, record, start};
    const CHILD: &str = "NHEVIO_DIAGNOSTICS_CONCURRENCY_FIXTURE";
    if let Some(dir) = std::env::var_os(CHILD) {
        start(std::path::Path::new(&dir));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                std::thread::spawn(|| {
                    for _ in 0..2_000 {
                        record(Event::ReconnectScheduled);
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let parent = Span::begin(Operation::HistorySnapshot, None);
        Span::begin(Operation::SqliteCommit, parent.id()).finish(true, None);
        parent.finish(true, Some(3));
        finish(true);
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "concurrent_producers_are_bounded_and_graceful_shutdown_drains",
        ])
        .env(CHILD, dir.path())
        .env_remove("NHEVIO_RUNTIME_LOG")
        .output()
        .unwrap();
    assert!(output.status.success());
    let body = std::fs::read_to_string(dir.path().join(PATH)).unwrap();
    let rows = records(&body);
    assert_eq!(rows.first().unwrap()["event"], "STARTUP_BEGIN");
    assert_eq!(rows.last().unwrap()["event"], "SHUTDOWN_COMPLETE");
    assert!(rows.len() < 16_000);
    let summary = &rows[rows.len() - 2];
    assert_eq!(summary["event"], "SESSION_SUMMARY");
    assert_eq!(summary["data"]["coverage"], "partial");
    let counts = &summary["data"]["admission"];
    let count = |field: &str| counts[field].as_u64().unwrap();
    assert_eq!(count("attempts"), 16_003); // startup, producers, two spans
    assert_eq!(
        count("attempts"),
        count("admitted")
            + count("rejected_full")
            + count("rejected_busy")
            + count("rejected_closed")
    );
    let ids = rows
        .iter()
        .filter_map(|r| r["data"]["attempt_seq"].as_u64())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(ids.len() as u64, count("admitted") - count("displaced"));
    assert_eq!(summary["data"]["queue_drained"], ids.len());
    assert_eq!(summary["data"]["storage"]["failed_writes"], 0);
    assert_eq!(summary["data"]["storage"]["unconfirmed_batch_rows"], 0);
    assert_eq!(summary["data"]["storage"]["capped_rows"], 0);
    assert!(rows
        .iter()
        .any(|r| r["data"]["dropped_records"].as_u64().unwrap_or(0) > 0));
}

#[test]
fn gui_error_and_escaping_panic_have_distinct_terminal_records() {
    use zalo_rust::lifecycle_diagnostics::{finish, observe_gui_unwind, record, start};

    const CHILD: &str = "NHEVIO_DIAGNOSTICS_GUI_EXIT_FIXTURE";
    const FAKE_PAYLOAD: &str = "synthetic-private-panic-payload";
    if let Ok(mode) = std::env::var(CHILD) {
        let profile = std::env::current_dir().unwrap();
        start(&profile);
        std::panic::set_hook(Box::new(|_| record(Event::PanicObserved)));
        let result = std::panic::catch_unwind(|| {
            observe_gui_unwind(|| {
                if mode == "panic" {
                    std::panic::panic_any(FAKE_PAYLOAD);
                }
                let worker = std::thread::spawn(|| std::panic::panic_any(FAKE_PAYLOAD));
                assert!(worker.join().is_err());
                Err::<(), _>(FAKE_PAYLOAD)
            })
        });
        match result {
            Ok(gui_result) => finish(gui_result.is_ok()),
            Err(payload) => assert_eq!(payload.downcast_ref::<&str>(), Some(&FAKE_PAYLOAD)),
        }
        return;
    }

    for (mode, terminal) in [("error", "GUI_EXIT_ERROR"), ("panic", "CRASH_DETECTED")] {
        let directory = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "gui_error_and_escaping_panic_have_distinct_terminal_records",
            ])
            .current_dir(directory.path())
            .env(CHILD, mode)
            .env_remove("NHEVIO_RUNTIME_LOG")
            .output()
            .unwrap();
        assert!(output.status.success());
        let body = std::fs::read_to_string(directory.path().join(PATH)).unwrap();
        assert_eq!(records(&body).last().unwrap()["event"], terminal);
        assert!(!body.contains(FAKE_PAYLOAD));
        assert!(
            !LogFile::new(directory.path(), LIMIT)
                .take_previous_unclean(0)
                .unwrap()
        );
    }
}

#[test]
fn v1_step_and_package_failure_log_no_import_details() {
    use zalo_rust::history_sync::BackupFailure;

    let directory = tempfile::tempdir().unwrap();
    let mut log = LogFile::new(directory.path(), LIMIT);
    log.event(1, Event::SyncV1PackageUnscoped).unwrap();
    log.event(1, Event::SyncV1PackageReceived).unwrap();
    log.event(1, BackupFailure::Storage(256).event()).unwrap();
    log.event(1, Event::SyncV1PackageFailed).unwrap();
    let body = std::fs::read_to_string(directory.path().join(PATH)).unwrap();
    let rows = records(&body);
    let expected = [
        "SYNC_V1_PACKAGE_UNSCOPED",
        "SYNC_V1_PACKAGE_RECEIVED",
        "SYNC_V1_STORAGE_FAILED",
        "SYNC_V1_PACKAGE_FAILED",
    ];
    assert_eq!(rows[0]["event"], "LOG_RECREATED");
    let sync_rows = &rows[1..];
    assert_eq!(sync_rows.len(), expected.len());
    for (row, event) in sync_rows.iter().zip(expected) {
        assert_eq!(row["subsystem"], "sync");
        assert_eq!(row["event"], event);
        assert!(row["data"].is_null());
    }
}

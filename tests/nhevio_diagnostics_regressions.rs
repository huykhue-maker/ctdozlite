use std::io::Write;
use zalo_rust::lifecycle_diagnostics::{Event, LogFile};

const PATH: &str = "logs/NHEVIO_RUNTIME.md";
const LIMIT: u64 = 16 * 1024;

fn records(body: &str) -> Vec<serde_json::Value> {
    body.lines()
        .filter_map(|line| serde_json::from_str(line).ok())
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
    std::fs::write(&path, b"{\"event\":\"STARTUP_BEGIN\",\"session_id\":\"ffffffffffffffff\",\"build_commit\":\"old\"}\n{\"event\":\"SHUTDOWN_COMPLETE\"}").unwrap();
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
        .write_all(b"{torn")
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

use zalo_rust::lifecycle_diagnostics::{append, Event};

#[test]
fn local_record_contains_only_lifecycle_and_numeric_counters() {
    let directory = tempfile::tempdir().unwrap();
    append(directory.path(), Event::ReconnectScheduled).unwrap();
    let body = std::fs::read_to_string(directory.path().join("diagnostics.ndjson")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(value["event"], "reconnect_scheduled");
    assert_eq!(value.as_object().unwrap().len(), 3);
    let counters = value["counters"].as_object().unwrap();
    assert_eq!(counters.len(), 4);
    for (name, value) in counters {
        assert!(matches!(
            name.as_str(),
            "private_bytes" | "working_set_bytes" | "handle_count" | "cpu_100ns"
        ));
        assert!(value.is_null() || value.is_u64());
    }
}

#[test]
fn a_full_log_is_not_extended() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("diagnostics.ndjson");
    let bytes = vec![b'x'; 128 * 1024];
    std::fs::write(&path, &bytes).unwrap();
    append(directory.path(), Event::Startup).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), bytes);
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

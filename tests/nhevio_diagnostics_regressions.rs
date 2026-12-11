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

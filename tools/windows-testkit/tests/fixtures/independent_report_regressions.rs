use super::{create, write_files, Sample};
use serde_json::{json, Value};
use std::fs;

#[test]
fn exported_memory_peaks_require_complete_process_samples() {
    let base = std::env::temp_dir().join(format!("testkit-review-peaks-{}", std::process::id()));
    let path = create(&base, "synthetic").unwrap();
    let rows = [
        Sample {
            phase: "idle",
            expected_processes: Some(2),
            memory_processes: 2,
            private_bytes: Some(120),
            working_set_bytes: Some(240),
            ..Sample::default()
        },
        Sample {
            phase: "idle",
            elapsed_ms: 1000,
            expected_processes: Some(2),
            memory_processes: 1,
            private_bytes: Some(860),
            working_set_bytes: Some(960),
            ..Sample::default()
        },
    ];
    write_files(&path, "standard", None, &json!({}), &[], &rows, None).unwrap();
    let report: Value = serde_json::from_reader(fs::File::open(path.join("BENCHMARK.json")).unwrap())
        .unwrap();
    let raw = fs::read_to_string(path.join("METRICS.csv")).unwrap();
    fs::remove_dir_all(&base).unwrap();

    assert_eq!(report["peak_private_bytes"], 120);
    assert_eq!(report["peak_working_set_bytes"], 240);
    assert_eq!(report["phases"][0]["peak_private_bytes"], 120);
    assert_eq!(report["phases"][0]["peak_working_set_bytes"], 240);
    assert!(raw.contains(",960,860,"));
}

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

fn observed(elapsed_ms: u64, processes: usize, matched: usize, cpu: f64) -> Sample {
    Sample {
        elapsed_ms,
        interval_ms: if elapsed_ms == 0 { 0 } else { 2_000 },
        phase: "idle",
        client: "lite",
        expected_processes: Some(processes),
        processes,
        memory_processes: processes,
        private_bytes: Some(10 * processes as u64),
        cpu_processes: matched,
        cpu_seconds_delta: (matched > 0).then_some(cpu / 50.0),
        cpu_percent_core: (matched > 0).then_some(cpu),
        cpu_percent_machine: (matched > 0).then_some(cpu / 4.0),
        ..Sample::default()
    }
}

#[test]
fn cpu_summaries_exclude_partial_intervals_but_keep_raw_observations() {
    let root = std::env::temp_dir().join(format!("testkit-coverage-{}", std::process::id()));
    let path = create(&root, "synthetic").unwrap();
    let rows = [
        observed(0, 1, 0, 0.0),
        observed(2000, 1, 1, 12.0),
        observed(4000, 2, 1, 88.0), // A child started.
        observed(6000, 1, 1, 77.0), // A child left before the second snapshot.
        observed(8000, 1, 1, 0.0),  // A measured zero, not a missing reading.
        Sample {
            expected_processes: None,
            ..observed(10000, 1, 1, 99.0)
        },
        observed(12000, 1, 1, 66.0), // Unknown membership at first endpoint.
        Sample {
            phase: "tray_idle",
            ..observed(14000, 1, 1, 55.0)
        },
    ];
    write_files(&path, "standard", None, &json!({}), &[], &rows, None).unwrap();
    let report: Value =
        serde_json::from_reader(fs::File::open(path.join("BENCHMARK.json")).unwrap()).unwrap();
    let raw = fs::read_to_string(path.join("METRICS.csv")).unwrap();
    let html = fs::read_to_string(path.join("REPORT.html")).unwrap();
    fs::remove_dir_all(&root).unwrap();

    assert_eq!(report["cpu_core"]["peak"], 12.0);
    assert_eq!(report["cpu_core"]["average"], 6.0);
    assert_eq!(report["cpu_machine"]["intervals"], 2);
    assert_eq!(report["cpu_machine"]["observed_ms"], 4000);
    assert_eq!(report["cpu_seconds_observed"], 0.24);
    assert_eq!(report["phases"][0]["cpu_machine"]["peak"], 3.0);
    assert_eq!(report["phases"][0]["excluded_cpu_ms"], 8000);
    assert_eq!(report["phases"][1]["excluded_cpu_ms"], 2000);
    assert!(report["phases"][1]["cpu_machine"].is_null());
    assert!(raw.contains(",88,22,"));
    let chart = html
        .split_once("CPU nhóm tiến trình (% công suất máy)</h2>")
        .unwrap()
        .1
        .split_once("</svg>")
        .unwrap()
        .0;
    assert!(chart.starts_with("<p>Thang dọc 0–3.00"));
    let path_data = chart.split_once("<path d='").unwrap().1.split_once('\'').unwrap().0;
    assert_eq!(path_data.matches('M').count(), 2);
    assert!(!path_data.contains('L'));
}

#[test]
#[ignore = "manual synthetic TestKit report export cost, not a live-client measurement"]
fn synthetic_report_export_cost() {
    use std::time::Instant;
    let root = std::env::temp_dir().join(format!("testkit-export-{}", std::process::id()));
    let path = create(&root, "synthetic").unwrap();
    let rows: Vec<_> = (0..900)
        .map(|i| {
            let mut row = observed(
                i * 2000,
                2,
                if i % 300 == 0 { 0 } else { 2 },
                (i % 7) as f64,
            );
            row.phase = ["idle", "minimized", "tray_idle"][i as usize / 300];
            if i % 300 == 0 {
                row.interval_ms = 0;
            }
            row
        })
        .collect();
    let export = || write_files(&path, "standard", None, &json!({}), &[], &rows, None).unwrap();
    export();
    let mut ms: Vec<_> = (0..51)
        .map(|_| {
            let start = Instant::now();
            export();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    let output_bytes: u64 = fs::read_dir(&path)
        .unwrap()
        .map(|f| f.unwrap().metadata().unwrap().len())
        .sum();
    fs::remove_dir_all(&root).unwrap();
    println!(
        "{}",
        json!({"task": "write_files", "rows": rows.len(), "iterations": ms.len(),
        "output_bytes":output_bytes,"min_ms":ms[0],"avg_ms":ms.iter().sum::<f64>() / ms.len() as f64,
        "p50_ms":ms[25],"p95_ms":ms[48],"p99_ms":ms[50]})
    );
}

#[test]
fn comparisons_reject_cross_attempt_and_incomplete_data() {
    use super::{comparison_cpu_core, observed_private_bytes};
    let mut rows = [observed(0, 1, 0, 0.0), observed(2000, 1, 1, 9.0)];
    assert_eq!(comparison_cpu_core(&rows), Some(9.0));
    rows[1].attempt = Some(2);
    assert_eq!(comparison_cpu_core(&rows), None);
    rows[0].attempt = Some(2);
    rows[0].client = "official";
    assert_eq!(comparison_cpu_core(&rows), None);
    rows[0].client = "lite";
    rows[1].expected_processes = Some(2);
    assert_eq!(comparison_cpu_core(&rows), None);
    assert_eq!(observed_private_bytes(&rows[1]), None);
    assert_eq!(observed_private_bytes(&rows[0]), Some(10));
}

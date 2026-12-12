//! Exercise short-lived media children in a dedicated process with no real devices.
use std::{
    process::Command,
    thread,
    time::{Duration, Instant},
};
use zalo_rust::{lifecycle_diagnostics as log, media};

#[test]
fn shutdown_cancels_a_stalled_transcode_and_rejects_late_work() {
    const MARKER: &str = "NHEVIO_TRANSCODE_FIXTURE";
    if let Some(marker) = std::env::var_os(MARKER) {
        std::fs::write(marker, b"ready").unwrap();
        thread::sleep(Duration::from_secs(4));
        return;
    }

    // The shutdown flag is process-wide. This integration binary owns a single test.
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("started");
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env(MARKER, &marker).arg("--nocapture");
    log::start(dir.path());
    let task = thread::spawn(move || {
        media::run_bounded_pipe_command(&mut cmd, Some(&[1; 131072]), Duration::from_secs(8), 4096)
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.is_file() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    let start = Instant::now();
    media::finish_codec_shutdown();
    let cleanup_us = start.elapsed().as_micros();
    let result = task.join().unwrap();
    let elapsed = start.elapsed();
    println!("MEDIA_STOP cleanup_us={cleanup_us} joined_us={} produced={}", elapsed.as_micros(), result.is_some());
    assert!(result.is_none());
    assert!(elapsed < Duration::from_secs(2));

    let late = dir.path().join("late");
    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.env(MARKER, &late).arg("--nocapture");
    assert!(media::run_bounded_pipe_command(&mut cmd, None, Duration::from_secs(1), 4096).is_none());
    assert!(!late.exists());
    if log::enabled() {
        log::finish(true);
        let body = std::fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
        assert!(!body.contains(MARKER));
        assert!(!body.contains(&*dir.path().to_string_lossy()));
        let rows: Vec<serde_json::Value> = body.lines().filter_map(|s| serde_json::from_str(s).ok()).collect();
        let sample = rows.iter().rev().find(|r| r["event"] == "RESOURCE_SAMPLE").unwrap();
        assert_eq!(sample["data"]["owned_media_children"], 0);
        assert_eq!(sample["data"]["media_children_started"], 1);
        assert_eq!(sample["data"]["media_children_reaped"], 1);
        assert_eq!(sample["data"]["media_children_cancelled"], 1);
        #[cfg(windows)]
        assert!(sample["data"]["counters"]["thread_count"].as_u64().unwrap() > 0);
    }
}

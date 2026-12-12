#[path = "../src/codec_process.rs"]
mod codec_process;

use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[test]
fn codec_cancel_releases_a_blocked_reader() {
    const FIXTURE: &str = "NHEVIO_STALLED_CODEC_TEST";
    if std::env::var_os(FIXTURE).is_some() {
        let mut output = std::io::stdout().lock();
        // Serial libtest can print the test name on the current line.
        output.write_all(b"\nready\n").unwrap();
        output.flush().unwrap();
        std::thread::sleep(Duration::from_secs(12));
        return;
    }

    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "codec_cancel_releases_a_blocked_reader",
            "--nocapture",
        ])
        .env(FIXTURE, "1")
        .stdout(Stdio::piped());
    let mut child = codec_process::MediaChild::spawn(&mut command).unwrap();
    let mut stdout = child.process.stdout.take().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let codec = codec_process::CodecProcess::supervise(child, move || flag.load(Ordering::Acquire));
    let mut reader = std::io::BufReader::new(&mut stdout);
    use std::io::BufRead;
    loop {
        let mut line = String::new();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "ready\n" || line == "ready\r\n" {
            break;
        }
    }
    let started = Instant::now();
    stop.store(true, Ordering::Release);
    let mut byte = [0];
    assert_eq!(reader.read(&mut byte).unwrap(), 0);
    drop(codec);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(codec_process::is_idle());
    assert_eq!(codec_process::totals(), [1, 1, 1, 0]);
    let mut stalled = codec_process::MediaChild::spawn(&mut command).unwrap();
    assert!(stalled.wait_bounded(Duration::from_millis(100)).is_none());
    drop(stalled);
    assert!(codec_process::is_idle());
    assert_eq!(codec_process::totals(), [2, 2, 1, 1]);
    codec_process::request_shutdown();
}

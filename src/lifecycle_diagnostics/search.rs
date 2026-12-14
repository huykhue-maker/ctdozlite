//! Elapsed work for the global sidebar message scan, not a user-input trace.

use std::{
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

struct Histogram([AtomicU64; 4]);

impl Histogram {
    const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 4])
    }

    fn observe(&self, duration: Duration) {
        let bucket = match duration.as_millis() {
            0..8 => 0,
            8..16 => 1,
            16..100 => 2,
            _ => 3,
        };
        self.0[bucket].fetch_add(1, Relaxed);
    }

    fn take(&self) -> [u64; 4] {
        self.0.each_ref().map(|n| n.swap(0, Relaxed))
    }
}

static SEARCH: Histogram = Histogram::new();

/// Records elapsed work on scope exit, including a caught unwind.
pub(crate) struct SearchTimer(Instant);

impl SearchTimer {
    /// With diagnostics disabled, skip even the clock read.
    pub(crate) fn begin() -> Option<Self> {
        super::enabled().then(|| Self(Instant::now()))
    }
}

impl Drop for SearchTimer {
    fn drop(&mut self) {
        SEARCH.observe(self.0.elapsed());
    }
}

/// Interval counts below 8 ms, [8, 16), [16, 100), and at least 100 ms.
pub(super) fn drain() -> [u64; 4] {
    SEARCH.take()
}

#[cfg(test)]
mod tests {
    use super::super::{writer, Event, LogFile, Runtime, RUNTIME};
    use super::*;

    #[test]
    fn sidebar_search_boundaries_and_reset() {
        let buckets = Histogram::new();
        for (i, us) in [0, 7_999, 8_000, 15_999, 16_000, 99_999, 100_000, u64::MAX]
            .into_iter()
            .enumerate()
        {
            buckets.observe(Duration::from_micros(us));
            let mut expected = [0; 4];
            expected[i / 2] = 1;
            assert_eq!(buckets.take(), expected);
        }
        assert_eq!(buckets.take(), [0; 4]);
    }

    fn in_child(name: &str) -> bool {
        const CHILD: &str = "NHEVIO_SEARCH_METRIC_CHILD";
        if std::env::var(CHILD).as_deref() == Ok(name) {
            return true;
        }
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                &format!("lifecycle_diagnostics::search::tests::{name}"),
                "--include-ignored",
                "--nocapture",
            ])
            .env(CHILD, name)
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        let out = String::from_utf8_lossy(&child.stdout);
        assert!(out.contains("1 passed"));
        for line in out.lines().filter(|s| s.starts_with("SIDEBAR_SEARCH_AB ")) {
            println!("{line}");
        }
        false
    }

    #[test]
    fn sidebar_search_is_aggregate_only() {
        if !in_child("sidebar_search_is_aggregate_only") {
            return;
        }
        assert!(SearchTimer::begin().is_none());
        assert_eq!(drain(), [0; 4]);
        assert!(RUNTIME.set(Runtime::new(1)).is_ok());
        let rt = RUNTIME.get().unwrap();
        for _ in 0..512 {
            let _guard = SearchTimer::begin().unwrap();
        }
        assert!(rt.queue.lock().unwrap().is_empty());
        assert!(rt.reserve.lock().unwrap().is_empty());
        assert!(rt.terminal.set(Event::ShutdownComplete).is_ok());
        rt.shutdown.store(true, Relaxed);
        assert!(SearchTimer::begin().is_none());
        let dir = tempfile::tempdir().unwrap();
        writer(rt, LogFile::new(dir.path(), 128 * 1024));
        let log = std::fs::read_to_string(dir.path().join("logs/NHEVIO_RUNTIME.md")).unwrap();
        let rows: Vec<serde_json::Value> = log
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .filter(|r: &serde_json::Value| r["event"] == "AGGREGATE")
            .collect();
        assert_eq!(rows.len(), 1);
        let counts: [u64; 4] =
            serde_json::from_value(rows[0]["data"]["sidebar_search_ms"].clone()).unwrap();
        assert_eq!(counts.iter().sum::<u64>(), 512);
        assert_eq!(drain(), [0; 4]);
    }

    #[test]
    #[ignore = "isolated producer overhead, no renderer or SQLite"]
    fn sidebar_search_cost() {
        if !in_child("sidebar_search_cost") {
            return;
        }
        const N: u64 = 100_000;
        fn sample(mut work: impl FnMut(u64)) -> u128 {
            let start = Instant::now();
            for i in 0..N {
                work(i);
            }
            start.elapsed().as_nanos()
        }
        let bare = || {
            sample(|i| {
                std::hint::black_box(i);
            })
        };
        let timed = || {
            sample(|i| {
                let _timer = SearchTimer::begin();
                std::hint::black_box(i);
            })
        };
        for active in [false, true] {
            if active {
                assert!(RUNTIME.set(Runtime::new(1)).is_ok());
            }
            for pass in 0..9 {
                let (base, hook);
                if pass % 2 == 0 {
                    base = bare();
                    hook = timed();
                } else {
                    hook = timed();
                    base = bare();
                }
                println!("\nSIDEBAR_SEARCH_AB active={active} pass={pass} n={N} base_ns={base} hook_ns={hook}");
            }
            assert_eq!(drain().iter().sum::<u64>(), if active { N * 9 } else { 0 });
        }
    }
}

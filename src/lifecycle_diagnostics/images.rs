//! Aggregate only fixed stages. No image key, URL, account or response leaves the worker.
use super::{AtomicU64, Relaxed, Value, json};

/// A counted transition in the existing thumbnail worker or upload queue.
#[derive(Clone, Copy)]
pub(crate) enum Stage {
    Requested,
    CacheHit,
    Network,
    Denied,
    Missing,
    Limited,
    OtherHttp,
    Timeout,
    Transport,
    BodyError,
    DecodeError,
    CacheWriteError,
    Decoded,
    QueueEviction,
    Uploaded,
}

const NAMES: [&str; 15] = [
    "requested", "cache_hit", "network", "denied", "missing", "limited",
    "other_http", "timeout", "transport", "body_error", "decode_error",
    "cache_write_error", "decoded", "queue_eviction", "uploaded",
];

type Counters = [AtomicU64; NAMES.len()];
static AVATAR: Counters = [const { AtomicU64::new(0) }; NAMES.len()];
static THUMB: Counters = [const { AtomicU64::new(0) }; NAMES.len()];

fn bucket(key: &str) -> Option<&'static Counters> {
    if key.starts_with("avt_") || key.starts_with("ava_") {
        Some(&AVATAR)
    } else if key.starts_with("thumb_") && !key.starts_with("thumb_backup_") {
        Some(&THUMB)
    } else {
        None
    }
}

/// Count one transition without retaining the lookup key or queuing per-image events.
pub(crate) fn count(key: &str, stage: Stage) {
    if super::enabled() {
        if let Some(counters) = bucket(key) {
            counters[stage as usize].fetch_add(1, Relaxed);
        }
    }
}

/// Group non-success responses without retaining a status, body or request.
pub(crate) fn http_failure(status: u16) -> Stage {
    match status {
        401 | 403 => Stage::Denied,
        404 | 410 => Stage::Missing,
        429 => Stage::Limited,
        _ => Stage::OtherHttp,
    }
}

fn take(counters: &Counters) -> Value {
    Value::Object(NAMES.iter().zip(counters).filter_map(|(name, counter)| {
        let n = counter.swap(0, Relaxed);
        (n > 0).then(|| (name.to_string(), Value::from(n)))
    }).collect())
}

/// Drain fixed counters on the existing writer cadence. Stages can cross windows.
pub(super) fn drain() -> Value {
    json!({"avatar": take(&AVATAR), "thumbnail": take(&THUMB)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_metrics_are_bounded_and_drain_once() {
        assert_eq!(Stage::Uploaded as usize + 1, NAMES.len());
        assert!(std::ptr::eq(bucket("avt_fixture").unwrap(), &AVATAR));
        assert!(std::ptr::eq(bucket("thumb_fixture").unwrap(), &THUMB));
        assert!(bucket("thumb_backup_fixture").is_none());
        assert!(bucket("unknown").is_none());
        let local: Counters = [const { AtomicU64::new(0) }; NAMES.len()];
        for code in [401, 403, 404, 410, 429, 500] {
            local[http_failure(code) as usize].fetch_add(1, Relaxed);
        }
        assert_eq!(take(&local), json!({"denied":2,"missing":2,"limited":1,"other_http":1}));
        assert_eq!(take(&local), json!({}));
    }
}

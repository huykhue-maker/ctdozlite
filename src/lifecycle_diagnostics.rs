//! Opt-in, bounded local lifecycle diagnostics with a fixed field allowlist.

use serde::Serialize;
use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_BYTES: u64 = 128 * 1024;
static ENABLED: AtomicBool = AtomicBool::new(false);
// Only background lifecycle writers share this short append section.
static WRITER: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Startup,
    ReconnectScheduled,
    SettingsQueueDrained,
    SyncRequested,
    SyncFallback,
}

#[derive(Default, Serialize)]
struct Counters {
    private_bytes: Option<u64>,
    working_set_bytes: Option<u64>,
    handle_count: Option<u32>,
    cpu_100ns: Option<u64>,
}

#[derive(Serialize)]
struct Entry {
    unix_ms: u64,
    event: Event,
    counters: Counters,
}

pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn record(event: Event) {
    if enabled() {
        let _ = append(Path::new("."), event);
    }
}

/// Write at most one bounded record to the selected local data directory.
pub fn append(directory: &Path, event: Event) -> io::Result<()> {
    let entry = Entry {
        unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64,
        event,
        counters: process_counters(),
    };
    let mut bytes = serde_json::to_vec(&entry)?;
    bytes.push(b'\n');
    let _guard = WRITER
        .lock()
        .map_err(|_| io::Error::other("diagnostics writer poisoned"))?;
    let mut options = OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let path = directory.join("diagnostics.ndjson");
    if std::fs::symlink_metadata(&path).is_ok_and(|stat| !stat.is_file()) {
        return Err(io::Error::other("diagnostics target is not a regular file"));
    }
    let mut file = options.open(path)?;
    if file.metadata()?.len().saturating_add(bytes.len() as u64) <= MAX_BYTES {
        file.write_all(&bytes)?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn process_counters() -> Counters {
    Counters::default()
}

#[cfg(windows)]
fn process_counters() -> Counters {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{GetCurrentProcess, GetProcessHandleCount, GetProcessTimes},
        },
    };
    let mut counters = Counters::default();
    let mut memory = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let mut handles = 0;
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);

    // SAFETY: The pseudo-handle is valid for this process and the output records are writable.
    unsafe {
        let process = GetCurrentProcess();
        if K32GetProcessMemoryInfo(
            process,
            (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            memory.cb,
        ) != 0
        {
            counters.private_bytes = Some(memory.PrivateUsage as u64);
            counters.working_set_bytes = Some(memory.WorkingSetSize as u64);
        }
        if GetProcessHandleCount(process, &mut handles) != 0 {
            counters.handle_count = Some(handles);
        }
        if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
            counters.cpu_100ns = Some(ticks(kernel).saturating_add(ticks(user)));
        }
    }
    counters
}

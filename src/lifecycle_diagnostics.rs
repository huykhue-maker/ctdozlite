//! Bounded, privacy-allowlisted runtime diagnostics for the GUI process.

use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const CAPACITY: usize = 256;
const RESERVE: u64 = 2048;
const TAIL_BYTES: u64 = 8192;
const COMMIT: &str = env!("NHEVIO_BUILD_SHA");
mod admission;
mod coverage;
mod search;
pub(crate) use search::SearchTimer;
use coverage::{Coverage, Storage};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();
static UNAVAILABLE: AtomicBool = AtomicBool::new(false);
static FIRST_WINDOW: OnceLock<WindowMetrics> = OnceLock::new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static FRAMES: Aggregate = Aggregate::new();
static DRAIN: Aggregate = Aggregate::new();
static TEXTURES: Aggregate = Aggregate::new();
static WASM: Aggregate = Aggregate::new();
static TEXTURE_CACHE: Mutex<Option<TextureCache>> = Mutex::new(None);
static TEXTURE_EVICTIONS: AtomicU64 = AtomicU64::new(0);
static WASM_FAILURES: AtomicU64 = AtomicU64::new(0);
static FRAME_BUCKETS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
const FRAME_MS: [u64; 7] = [2, 4, 8, 16, 32, 64, 128];

/// Fixed event codes. No event accepts strings or application identifiers.
#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Event {
    StartupBegin,
    FirstWindowVisible,
    ApplicationReady,
    LoginBegin,
    LoginComplete,
    LoginFailed,
    InitialSync,
    SyncRequested,
    SyncQueued,
    SyncFallback,
    SyncV2InitFailed,
    SyncV2DispatchFailed,
    SyncV2NoResponse,
    SyncV1Accepted,
    SyncV1PreparationWait,
    SyncV1PreparationTimeout,
    SyncV1PackageUnscoped,
    SyncV1PackageReceived,
    SyncV1DownloadFailed,
    SyncV1DownloadTimeout,
    SyncV1DownloadTransport,
    SyncV1DownloadDenied,
    SyncV1DownloadLimited,
    SyncV1DownloadMissing,
    SyncV1DownloadHttp,
    SyncV1DownloadBody,
    SyncV1DownloadShort,
    SyncV1DecryptFailed,
    SyncV1DirectoryFailed,
    SyncV1DecompressFailed,
    SyncV1StagingFailed,
    SyncV1MappingFailed,
    SyncV1ConversationFailed,
    SyncV1StorageFailed,
    SyncV1PackageFailed,
    SyncV1RequestFailed,
    SyncV1ErrorMinusOne,
    SyncV1TransferFailed,
    SyncConfirmationTimeout,
    SyncCursorHeld,
    SyncRequestStopped,
    SyncCorrelationMissing,
    SyncHistoricalControlsSkipped,
    SyncMappingConflict,
    SyncV2BatchFailed,
    SyncV2QueueFull,
    SyncV2TrackingFull,
    SyncV2TransferError,
    SyncV2StaleControl,
    SyncV2Partial,
    SyncV2Failed,
    SyncV2Cancelled,
    SyncV2MetadataRetry,
    SyncPhoneImported,
    WindowMinimized,
    WindowRestored,
    TrayEnter,
    TrayExit,
    IdleBegin,
    IdleEnd,
    Resume,
    NetworkDisconnected,
    NetworkAuthenticationRefused,
    NetworkAccessRefused,
    NetworkBackoffRequested,
    NetworkReconnected,
    ReconnectScheduled,
    ShutdownBegin,
    SettingsQueueDrained,
    ShutdownComplete,
    GuiExitError,
    AbnormalTermination,
    CrashDetected,
    PanicObserved,
    LogRecreated,
    LogLimitReached,
    ResourceSample,
    Aggregate,
    OperationComplete,
    GroupRoster,
    FunctionalCheck,
    Anomaly,
    SessionSummary,
}

impl Event {
    fn critical(self) -> bool {
        matches!(
            self,
            Self::StartupBegin
                | Self::ShutdownBegin
                | Self::ShutdownComplete
                | Self::GuiExitError
                | Self::CrashDetected
                | Self::PanicObserved
                | Self::NetworkAuthenticationRefused
                | Self::NetworkAccessRefused
                | Self::LoginFailed
                | Self::AbnormalTermination
        )
    }

    fn subsystem(self) -> &'static str {
        match self {
            Self::LoginBegin | Self::LoginComplete | Self::LoginFailed => "auth",
            Self::InitialSync
            | Self::SyncRequested
            | Self::SyncQueued
            | Self::SyncFallback
            | Self::SyncV2InitFailed
            | Self::SyncV2DispatchFailed
            | Self::SyncV2NoResponse
            | Self::SyncV1Accepted
            | Self::SyncV1PreparationWait
            | Self::SyncV1PreparationTimeout
            | Self::SyncV1PackageUnscoped
            | Self::SyncV1PackageReceived
            | Self::SyncV1DownloadFailed
            | Self::SyncV1DownloadTimeout
            | Self::SyncV1DownloadTransport
            | Self::SyncV1DownloadDenied
            | Self::SyncV1DownloadLimited
            | Self::SyncV1DownloadMissing
            | Self::SyncV1DownloadHttp
            | Self::SyncV1DownloadBody
            | Self::SyncV1DownloadShort
            | Self::SyncV1DecryptFailed
            | Self::SyncV1DirectoryFailed
            | Self::SyncV1DecompressFailed
            | Self::SyncV1StagingFailed
            | Self::SyncV1MappingFailed
            | Self::SyncV1ConversationFailed
            | Self::SyncV1StorageFailed
            | Self::SyncV1PackageFailed
            | Self::SyncV1RequestFailed
            | Self::SyncV1ErrorMinusOne
            | Self::SyncV1TransferFailed
            | Self::SyncConfirmationTimeout
            | Self::SyncV2BatchFailed
            | Self::SyncV2QueueFull
            | Self::SyncV2TrackingFull
            | Self::SyncV2TransferError
            | Self::SyncV2StaleControl
            | Self::SyncV2Partial
            | Self::SyncV2Failed
            | Self::SyncV2Cancelled
            | Self::SyncV2MetadataRetry
            | Self::SyncPhoneImported => "sync",
            Self::NetworkDisconnected | Self::NetworkReconnected | Self::ReconnectScheduled
            | Self::NetworkAuthenticationRefused | Self::NetworkAccessRefused | Self::NetworkBackoffRequested => {
                "network"
            }
            Self::WindowMinimized
            | Self::WindowRestored
            | Self::TrayEnter
            | Self::TrayExit
            | Self::FirstWindowVisible
            | Self::ApplicationReady
            | Self::Aggregate => "gui",
            Self::ResourceSample => "process",
            Self::GroupRoster => "group",
            Self::FunctionalCheck => "correctness",
            _ => "lifecycle",
        }
    }
}

/// Stable names of measured boundaries, independent of the data flowing through them.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    HistorySnapshot,
    SqliteBeginImmediate,
    SqliteCommit,
    SqliteRollback,
    PhoneSync,
    ServerRefresh,
    SyncV2Batch,
    SyncV2Download,
    SyncV2Decode,
    SyncV2TransformPersist,
    SyncV2Hydrate,
    ThreadCacheWrite,
    WasmCompile,
    WasmInstantiate,
    MediaCleanup,
}

impl Operation {
    fn subsystem(self) -> &'static str {
        match self {
            Self::HistorySnapshot | Self::SqliteBeginImmediate | Self::SqliteCommit | Self::SqliteRollback => "sqlite",
            Self::PhoneSync
            | Self::ServerRefresh
            | Self::SyncV2Batch
            | Self::SyncV2Decode
            | Self::SyncV2TransformPersist => "sync",
            Self::SyncV2Download => "network",
            Self::SyncV2Hydrate => "sqlite",
            Self::ThreadCacheWrite => "cache",
            Self::WasmCompile | Self::WasmInstantiate => "wasmtime",
            Self::MediaCleanup => "media",
        }
    }
}

#[derive(Clone, Copy, Serialize)]
struct Work {
    operation: Operation,
    id: u64,
    parent: Option<u64>,
    duration_us: u64,
    ok: bool,
    items: Option<u64>,
}

/// Monotonic span for coarse operation boundaries. Constructing a disabled span is cheap.
pub struct Span {
    operation: Operation,
    start: Option<Instant>,
    id: u64,
    parent: Option<u64>,
}

impl Span {
    /// Starts a span with an optional parent generated by this module.
    pub fn begin(operation: Operation, parent: Option<u64>) -> Self {
        let rt = RUNTIME.get();
        let id = rt.map_or(0, |rt| rt.session ^ NEXT_ID.fetch_add(1, Relaxed));
        Self {
            operation,
            start: rt.map(|_| Instant::now()),
            id,
            parent,
        }
    }

    /// Returns a technical identifier for child spans.
    pub fn id(&self) -> Option<u64> {
        self.start.map(|_| self.id)
    }

    /// Records outcome and optional volume. Error payloads are intentionally excluded.
    pub fn finish(self, ok: bool, items: Option<u64>) {
        if let Some(start) = self.start {
            let work = Work {
                operation: self.operation,
                id: self.id,
                parent: self.parent,
                duration_us: micros(start.elapsed()),
                ok,
                items,
            };
            enqueue(Event::OperationComplete, Some(work));
        }
    }
}

struct Runtime {
    session: u64,
    started: Instant,
    queue: Mutex<VecDeque<Pending>>,
    wake: Condvar,
    reserve: Mutex<VecDeque<Pending>>,
    reserve_ready: AtomicBool,
    admission: admission::Admission,
    worker: OnceLock<std::thread::Thread>,
    done: Mutex<()>,
    timed_out: AtomicBool,
    output_failed: AtomicBool,
    capped: AtomicBool,
    shutdown: AtomicBool,
    terminal: OnceLock<Event>,
    stopped: AtomicBool,
    idle: AtomicBool,
    profile: AtomicU64,
}

#[derive(Clone, Copy)]
struct Pending {
    sequence: u64,
    timestamp: u64,
    elapsed_us: u64,
    event: Event,
    work: Option<Work>,
    evidence: Option<Evidence>,
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn micros(elapsed: Duration) -> u64 {
    elapsed.as_micros().min(u128::from(u64::MAX)) as u64
}

// Read only the preference before starting the writer. Older profiles opt in
// by default. Fail closed on unreadable or malformed settings.
fn profile_allows_logging(profile: &Path) -> Option<bool> {
    #[derive(serde::Deserialize)]
    struct Preference {
        #[serde(default = "default_enabled")]
        runtime_log_enabled: bool,
    }
    fn default_enabled() -> bool {
        true
    }
    match File::open(profile.join("app_settings.json")) {
        Ok(file) => serde_json::from_reader::<_, Preference>(io::BufReader::new(file))
            .ok()
            .map(|preference| preference.runtime_log_enabled),
        Err(error) => (error.kind() == io::ErrorKind::NotFound).then_some(true),
    }
}

/// Starts the file writer after the profile's single-instance lock is held.
pub fn start(profile: &Path) {
    if std::env::var("NHEVIO_RUNTIME_LOG").is_ok_and(|v| matches!(v.as_str(), "off" | "0"))
    {
        return;
    }
    match profile_allows_logging(profile) {
        Some(true) => (),
        Some(false) => return,
        None => {
            UNAVAILABLE.store(true, Relaxed);
            return;
        }
    }
    let Ok(random) = getrandom::u64() else {
        UNAVAILABLE.store(true, Relaxed);
        return;
    };
    if RUNTIME.set(Runtime::new(random)).is_err() {
        return;
    }
    let limit = std::env::var("NHEVIO_RUNTIME_LIMIT_MIB")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|n| (1..=512).contains(n))
        .unwrap_or(64)
        * 1024
        * 1024;
    record(Event::StartupBegin);
    let file = LogFile::new(profile, limit);
    let spawned = std::thread::Builder::new()
        .name("nhevio-runtime-log".into())
        .spawn(move || {
            let Some(rt) = RUNTIME.get() else { return };
            let _guard = admission::OnStop(rt);
            let _ = rt.worker.set(std::thread::current());
            writer(rt, file);
        });
    if spawned.is_err() {
        if let Some(rt) = RUNTIME.get() {
            rt.stopped.store(true, Relaxed);
        }
    }
}

/// Returns whether diagnostics are active for this process.
pub fn enabled() -> bool {
    RUNTIME
        .get()
        .is_some_and(|rt| !rt.stopped.load(Relaxed) && !rt.shutdown.load(Relaxed))
}

/// Last writer observation, not a guarantee about the current filesystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Disabled,
    Unavailable,
    Active,
    OutputFailed,
    Capped,
    Stopped,
}

pub fn status() -> Status {
    match RUNTIME.get() {
        None if UNAVAILABLE.load(Relaxed) => Status::Unavailable,
        None => Status::Disabled,
        Some(rt) if rt.shutdown.load(Relaxed) => Status::Stopped,
        Some(rt) if rt.stopped.load(Relaxed) => Status::Unavailable,
        Some(rt) if rt.output_failed.load(Relaxed) => Status::OutputFailed,
        Some(rt) if rt.capped.load(Relaxed) => Status::Capped,
        Some(_) => Status::Active,
    }
}

/// Enqueues an allowlisted event without waiting on file I/O.
pub fn record(event: Event) {
    enqueue(event, None);
}

#[derive(Serialize)]
struct WindowMetrics {
    native_scale_percent: Option<u16>,
    backend: Option<&'static str>,
    gl_version: Option<[u32; 2]>,
}

/// Keep only numbers and a fixed backend label from the already initialized renderer.
pub(crate) fn first_window(scale: Option<f32>, gl: Option<&eframe::glow::Version>) {
    let _ = FIRST_WINDOW.set(WindowMetrics {
        native_scale_percent: scale
            .map(|s| (s * 100.0).round())
            .filter(|s| (1.0..=u16::MAX as f32).contains(s))
            .map(|s| s as u16),
        backend: gl.map(|v| if v.is_embedded { "glow_gles" } else { "glow_opengl" }),
        gl_version: gl.map(|v| [v.major, v.minor]),
    });
    record(Event::FirstWindowVisible);
}

mod correctness;
pub(crate) mod images;
pub use correctness::{Check, Finding, RosterCheck};
pub(crate) use correctness::{Evidence, roster_unavailable, stale_roster, operation_id};

fn enqueue(event: Event, work: Option<Work>) {
    queue_entry(event, work, None)
}

fn queue_entry(event: Event, work: Option<Work>, evidence: Option<Evidence>) {
    if let Some(rt) = RUNTIME.get() {
        rt.admit(event, work, evidence);
    }
}

/// Marks a state transition and keeps idle sampling at a wider interval.
pub fn set_idle(idle: bool) {
    if let Some(rt) = RUNTIME.get() {
        if rt.idle.swap(idle, Relaxed) != idle {
            record(if idle {
                Event::IdleBegin
            } else {
                Event::IdleEnd
            });
        }
    }
}

/// Updates the state label using only a fixed numeric profile code.
pub fn set_profile(profile: crate::performance::Profile) {
    if let Some(rt) = RUNTIME.get() {
        rt.profile.store(
            match profile {
                crate::performance::Profile::Eco => 1,
                crate::performance::Profile::Balanced => 2,
                crate::performance::Profile::Performance => 3,
            },
            Relaxed,
        );
    }
}

/// Stops logging after the event loop has returned. Waiting is bounded even if storage stalls.
pub fn finish(clean: bool) {
    finish_with(if clean {
        Event::ShutdownComplete
    } else {
        Event::GuiExitError
    });
}

/// Records a panic escaping the GUI boundary before propagating its original payload.
pub fn observe_gui_unwind<T>(run_gui: impl FnOnce() -> T) -> T {
    if !enabled() {
        return run_gui();
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(run_gui)) {
        Ok(result) => result,
        Err(payload) => {
            finish_with(Event::CrashDetected);
            std::panic::resume_unwind(payload);
        }
    }
}

fn finish_with(event: Event) {
    let Some(rt) = RUNTIME.get() else { return };
    if rt.terminal.set(event).is_err() {
        return;
    }
    let done = rt.done.lock().unwrap_or_else(|e| e.into_inner());
    rt.shutdown
        .store(true, std::sync::atomic::Ordering::Release);
    rt.signal();
    if let Ok((_guard, wait)) = rt
        .wake
        .wait_timeout_while(done, Duration::from_millis(500), |_| {
            !rt.stopped.load(Relaxed)
        })
    {
        if wait.timed_out() {
            rt.timed_out.store(true, Relaxed);
        }
    }
}

struct Aggregate {
    count: AtomicU64,
    sum: AtomicU64,
    peak: AtomicU64,
    items: AtomicU64,
}
impl Aggregate {
    const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            items: AtomicU64::new(0),
        }
    }
    fn add(&self, duration: u64, items: u64) {
        self.count.fetch_add(1, Relaxed);
        self.sum.fetch_add(duration, Relaxed);
        self.peak.fetch_max(duration, Relaxed);
        self.items.fetch_add(items, Relaxed);
    }
    fn drain(&self) -> Value {
        let n = self.count.swap(0, Relaxed);
        let sum = self.sum.swap(0, Relaxed);
        json!({"count":n,"total_us":sum,"mean_us": (n > 0).then(|| sum / n),
            "max_us":self.peak.swap(0,Relaxed),"items":self.items.swap(0,Relaxed)})
    }
}

/// Counts GUI updates and buckets their wall duration without logging individual input events.
pub fn gui_update(duration: Duration) {
    if !enabled() {
        return;
    }
    let us = micros(duration);
    FRAMES.add(us, 0);
    let i = FRAME_MS.partition_point(|limit| us > limit * 1000);
    FRAME_BUCKETS[i].fetch_add(1, Relaxed);
}

/// Counts drained GUI events. The std channel does not expose exact queue depth.
pub fn gui_drain(duration: Duration, count: u64, reached_frame_budget: bool) {
    if enabled() {
        DRAIN.add(micros(duration), count);
        if reached_frame_budget {
            DRAIN_BUDGET.fetch_add(1, Relaxed);
        }
    }
}
static DRAIN_BUDGET: AtomicU64 = AtomicU64::new(0);

/// Counts texture uploads and the estimated uploaded RGBA bytes.
pub fn texture_upload(duration: Duration, rgba_bytes: u64) {
    if enabled() {
        TEXTURES.add(micros(duration), rgba_bytes);
    }
}

/// Aggregates guarded Wasm work without copying input or logging per-message records.
pub fn wasm_execution(duration: Duration, ok: bool) {
    WASM.add(micros(duration), 0);
    if !ok {
        WASM_FAILURES.fetch_add(1, Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct TextureCache {
    pub(crate) estimated_rgba_bytes: u64,
    pub(crate) budget_bytes: u64,
    pub(crate) item_count: usize,
}

pub(crate) fn texture_cache(cache: TextureCache) {
    if let Ok(mut snapshot) = TEXTURE_CACHE.try_lock() {
        *snapshot = Some(cache);
    }
}

pub(crate) fn texture_evictions(count: usize) {
    if count > 0 && enabled() {
        TEXTURE_EVICTIONS.fetch_add(count as u64, Relaxed);
    }
}

fn percentile_upper_ms(buckets: &[u64; 8], percentile: u64, minimum: u64) -> Option<u64> {
    let count: u64 = buckets.iter().sum();
    if count < minimum {
        return None;
    }
    let rank = (count * percentile).div_ceil(100);
    let mut seen = 0;
    FRAME_MS.iter().zip(buckets).find_map(|(&ms, count)| {
        seen += count;
        (seen >= rank).then_some(ms)
    })
}

fn writer(rt: &Runtime, mut file: LogFile) {
    let mut last_flush = Instant::now();
    let mut last_sample = None::<Instant>;
    let mut last_anomaly: Option<Instant> = None;
    let mut prior_cpu: Option<(Instant, u64)> = None;
    let mut previous_memory = None::<(u64, u64, Option<bool>)>;
    let mut idle_memory_steps = 0_u8;
    let mut idle = false;
    let mut pending = Vec::with_capacity(CAPACITY);
    let mut coverage = Coverage::default();
    loop {
        let now = Instant::now();
        let stopping = rt.shutdown.load(std::sync::atomic::Ordering::Acquire);
        let interval = Duration::from_secs(if rt.idle.load(Relaxed) { 300 } else { 60 });
        let sample_wait = last_sample.map_or(Duration::ZERO, |last| {
            interval.saturating_sub(now.duration_since(last))
        });
        let due = sample_wait.is_zero();
        let Ok(mut queue) = rt.queue.lock() else {
            return;
        };
        let stopping = stopping || rt.shutdown.load(std::sync::atomic::Ordering::Acquire);
        let urgent = rt.reserve_ready.load(std::sync::atomic::Ordering::Acquire)
            || queue.iter().any(|entry| entry.event.critical());
        let flush = stopping
            || urgent
            || (!queue.is_empty() && now.duration_since(last_flush) >= Duration::from_secs(5));
        if !flush && !due {
            let delay = if queue.is_empty() {
                sample_wait
            } else {
                sample_wait
                    .min(Duration::from_secs(5).saturating_sub(now.duration_since(last_flush)))
            };
            drop(queue);
            std::thread::park_timeout(delay);
            continue;
        }
        pending.extend(queue.drain(..));
        drop(queue);
        rt.drain_reserve(&mut pending, stopping);

        let before = file.storage.errors();
        let previous_unclean = file.take_previous_unclean(rt.session).unwrap_or(false);
        for entry in pending.drain(..) {
            coverage.observe(&entry);
            let mut fields = entry.work.map_or_else(
                || {
                    if let Some(evidence) = entry.evidence {
                        let mut fields = json!(evidence);
                        fields["elapsed_session_us"] = json!(entry.elapsed_us);
                        fields
                    } else if entry.event == Event::StartupBegin {
                        json!({"elapsed_session_us":entry.elapsed_us,"environment":environment()})
                    } else if entry.event == Event::FirstWindowVisible {
                        json!({"elapsed_session_us":entry.elapsed_us,"window":FIRST_WINDOW.get()})
                    } else {
                        json!({"elapsed_session_us":entry.elapsed_us})
                    }
                },
                |w| json!(w),
            );
            fields["attempt_seq"] = json!(entry.sequence);
            file.write_at(
                rt.session,
                entry.event,
                entry.timestamp,
                fields,
                entry.work.map(|w| w.operation.subsystem()),
            )
            .ok();
        }
        if previous_unclean {
            file.write(
                rt.session,
                Event::AbnormalTermination,
                json!({"reason":"previous_session_without_completion"}),
            )
            .ok();
        }
        if due || stopping {
            let counters = process_counters();
            let cpu_core_pct =
                counters
                    .cpu_100ns
                    .zip(prior_cpu)
                    .and_then(|(cpu, (t, previous))| {
                        let elapsed = now.saturating_duration_since(t).as_secs_f64();
                        (elapsed > 0.0)
                            .then(|| cpu.saturating_sub(previous) as f64 / (100_000.0 * elapsed))
                    });
            let cpu_pct = cpu_core_pct
                .zip(system_logical_processors())
                .map(|(cpu, logical)| cpu / f64::from(logical));
            prior_cpu = counters.cpu_100ns.map(|cpu| (now, cpu));
            let power = crate::performance::Hardware::read();
            let current_idle = rt.idle.load(Relaxed);
            let profile = rt.profile.load(Relaxed);
            let memory = counters
                .private_bytes
                .map(|bytes| (bytes, profile, power.on_ac));
            let comparable = current_idle && idle;
            let idle_growth = memory.zip(previous_memory).and_then(
                |((bytes, profile, ac), (before, prior_profile, prior_ac))| {
                    (comparable && profile == prior_profile && ac == prior_ac)
                        .then(|| bytes.saturating_sub(before))
                },
            );
            idle_memory_steps = if idle_growth.is_some_and(|bytes| bytes >= 8 * 1024 * 1024) {
                idle_memory_steps.saturating_add(1)
            } else {
                0
            };
            previous_memory = memory;
            let [started, reaped, cancelled, timeouts] = crate::codec_process::totals();
            file.write(rt.session, Event::ResourceSample, json!({
                "scope":"current_process_only", "interval_ms":last_sample.map(|t| now.duration_since(t).as_millis() as u64),
                "codec_supervisors":crate::codec_process::live_count(),
                "owned_media_children":crate::codec_process::active_count(),
                "media_children_started":started,"media_children_reaped":reaped,
                "media_children_cancelled":cancelled,"media_children_timed_out":timeouts,
                "ws_outbound_queued":crate::socket::outbound_queue_depth(),
                "system_commit_bytes":counters.system_commit_bytes,
                "system_commit_limit_bytes":counters.system_commit_limit_bytes,
                "counters":counters, "cpu_machine_pct":cpu_pct, "cpu_one_logical_pct":cpu_core_pct, "on_ac":power.on_ac,
                "memory_load_pct":power.memory_load_percent,"profile_code":profile,
                "idle":current_idle
            })).ok();
            let drain_budget = DRAIN_BUDGET.swap(0, Relaxed);
            let frame_buckets = FRAME_BUCKETS.each_ref().map(|slot| slot.swap(0, Relaxed));
            let dropped = rt.admission.interval_drops();
            file.write(rt.session, Event::Aggregate, json!({
                "gui_updates":FRAMES.drain(),"drain":DRAIN.drain(),"texture_uploads":TEXTURES.drain(),
                "image_stages":images::drain(),
                "sidebar_search_ms":search::drain(),
                "texture_cache":TEXTURE_CACHE.lock().ok().and_then(|snapshot| *snapshot),
                "texture_evictions":TEXTURE_EVICTIONS.swap(0, Relaxed),
                "frame_bucket_upper_ms":FRAME_MS,
                "frame_bucket_counts":frame_buckets,
                "frame_p50_upper_ms":percentile_upper_ms(&frame_buckets, 50, 20),
                "frame_p95_upper_ms":percentile_upper_ms(&frame_buckets, 95, 20),
                "frame_p99_upper_ms":percentile_upper_ms(&frame_buckets, 99, 100),
                "wasm_calls":WASM.drain(),"wasm_errors":WASM_FAILURES.swap(0, Relaxed),
                "drain_budget_hits":drain_budget,"dropped_records":dropped,
                "admission":rt.admission.snapshot(), "storage":file.storage
            })).ok();
            if (drain_budget >= 8
                || idle_memory_steps >= 3
                || (comparable && cpu_pct.is_some_and(|p| p >= 5.0)))
                && last_anomaly.is_none_or(|t| t.elapsed() >= Duration::from_secs(300))
            {
                coverage.anomalies += 1;
                file.write(rt.session, Event::Anomaly, json!({
                    "reason": if drain_budget >= 8 {"gui_backlog_indicator"}
                        else if idle_memory_steps >= 3 {"persistent_private_bytes_growth_while_idle"}
                        else {"process_cpu_while_idle"},
                    "private_bytes_delta":idle_growth, "consecutive_growth_intervals":idle_memory_steps,
                    "drain_budget_hits":drain_budget,"cpu_machine_pct":cpu_pct
                })).ok();
                last_anomaly = Some(now);
            }
            idle = current_idle;
            last_sample = Some(now);
        }
        if stopping {
            // Account for the final event batch before describing its coverage.
            let _ = file.close_batch();
            let summary = coverage.summary(rt, &file.storage);
            let _ = file.write(rt.session, Event::SessionSummary, summary);
            // This is the final row so the next launch can classify the previous session from the tail.
            if let Some(event) = rt.terminal.get() {
                file.write(rt.session, *event, Value::Null).ok();
            }
            let _ = file.close_batch();
            return;
        }
        let _ = file.close_batch();
        rt.capped.store(file.capped, Relaxed);
        rt.output_failed
            .store(file.storage.errors() != before, Relaxed);
        last_flush = now;
    }
}

/// An append-only Markdown file backed by typed JSON Lines.
pub struct LogFile {
    path: PathBuf,
    limit: u64,
    capped: bool,
    checked_previous: bool,
    check_cap: bool,
    batch_rows: u64,
    storage: Storage,
    batch: Option<(BufWriter<File>, u64)>,
}
impl LogFile {
    /// Selects the path under the already resolved writable application profile.
    pub fn new(profile: &Path, limit: u64) -> Self {
        Self {
            path: profile.join("logs/NHEVIO_RUNTIME.md"),
            limit,
            capped: false,
            checked_previous: false,
            check_cap: true,
            batch_rows: 0,
            storage: Storage::default(),
            batch: None,
        }
    }

    /// Checks only the last bounded portion of the file once per writer.
    pub fn take_previous_unclean(&mut self, session: u64) -> io::Result<bool> {
        if self.checked_previous {
            return Ok(false);
        }
        let tail = self.tail().inspect_err(|_| self.storage.tail_errors += 1)?;
        self.checked_previous = true;
        let Some(last) = tail else {
            return Ok(false);
        };
        Ok(last["session_id"]
            .as_str()
            .is_some_and(|id| id != format!("{session:016x}"))
            && !matches!(
                last["event"].as_str(),
                Some(
                    "SHUTDOWN_COMPLETE" | "GUI_EXIT_ERROR" | "CRASH_DETECTED" | "LOG_LIMIT_REACHED"
                )
            ))
    }

    fn tail(&self) -> io::Result<Option<Value>> {
        if self
            .path
            .parent()
            .is_some_and(|dir| fs::symlink_metadata(dir).is_ok_and(|meta| !meta.is_dir()))
            || fs::symlink_metadata(&self.path).is_ok_and(|meta| !meta.is_file())
        {
            return Err(io::Error::other("invalid log target"));
        }
        let mut file = match OpenOptions::new().read(true).open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))?;
        let mut data = Vec::new();
        file.take(TAIL_BYTES).read_to_end(&mut data)?;
        // A partial final line is ignored, including when it happens to contain valid JSON.
        let mut lines = data.split(|&b| b == b'\n').rev();
        lines.next();
        Ok(lines.find_map(|line| {
            let record = serde_json::from_slice::<Value>(line).ok()?;
            (record["event"].is_string() && record["session_id"].is_string()).then_some(record)
        }))
    }

    /// Appends one typed lifecycle event. Disk errors are returned to the writer, not the app.
    pub fn event(&mut self, session: u64, event: Event) -> io::Result<()> {
        let result = self.write(session, event, Value::Null);
        result.and(self.close_batch())
    }

    fn write(&mut self, session: u64, event: Event, fields: Value) -> io::Result<()> {
        self.write_at(session, event, unix_ms(), fields, None)
    }

    fn write_at(
        &mut self,
        session: u64,
        event: Event,
        timestamp: u64,
        fields: Value,
        subsystem: Option<&str>,
    ) -> io::Result<()> {
        let result = self.try_write(session, event, timestamp, fields, subsystem);
        if result.is_err() {
            self.storage.failed_writes += 1;
            self.fail_batch();
        } else if self.capped {
            self.storage.capped_rows += 1;
        } else {
            self.batch_rows += 1;
        }
        result
    }

    fn fail_batch(&mut self) {
        self.storage.unconfirmed_batch_rows += std::mem::take(&mut self.batch_rows);
        self.capped = false;
        self.check_cap = true;
    }

    fn try_write(
        &mut self,
        session: u64,
        event: Event,
        timestamp: u64,
        fields: Value,
        subsystem: Option<&str>,
    ) -> io::Result<()> {
        let (mut file, len) = match self.batch.take() {
            Some(open) => open,
            None => {
                let (mut file, len) = self.open()?;
                let len = self.separate_torn_row(&mut file, len)?;
                (BufWriter::with_capacity(16 * 1024, file), len)
            }
        };
        match self.append(&mut file, len, session, event, timestamp, fields, subsystem) {
            Ok(len) => {
                self.batch = Some((file, len));
                Ok(())
            }
            Err(error) => {
                // After partial I/O, the next batch must reopen and inspect the actual tail.
                let _ = file.into_parts();
                Err(error)
            }
        }
    }

    fn close_batch(&mut self) -> io::Result<()> {
        let Some((mut buffer, _)) = self.batch.take() else {
            return Ok(());
        };
        let result = buffer.flush();
        if result.is_err() {
            // Drop would otherwise attempt to write the remaining buffered bytes again.
            let _ = buffer.into_parts();
            self.storage.flush_errors += 1;
            self.fail_batch();
        } else {
            self.storage.flushed_rows += std::mem::take(&mut self.batch_rows);
        }
        result
    }

    fn open(&self) -> io::Result<(File, u64)> {
        let parent = self.path.parent().expect("log always has a parent");
        fs::create_dir_all(parent)?;
        if !fs::symlink_metadata(parent)?.is_dir() {
            return Err(io::Error::other("invalid log directory"));
        }
        if fs::symlink_metadata(&self.path).is_ok_and(|stat| !stat.is_file()) {
            return Err(io::Error::other("invalid log target"));
        }
        let mut options = OpenOptions::new();
        options.read(true).append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
            options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        }
        let file = options.open(&self.path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(io::Error::other("invalid open log target"));
        }
        Ok((file, metadata.len()))
    }

    fn separate_torn_row(&mut self, file: &mut File, len: u64) -> io::Result<u64> {
        if len == 0 || len >= self.limit || self.capped {
            return Ok(len);
        }
        file.seek(SeekFrom::Start(len - 1))?;
        let mut byte = [0];
        file.read_exact(&mut byte)?;
        // A JSON object without its final newline is uncommitted, even if it parses.
        const TORN: &[u8] = b" [incomplete]\n";
        if byte[0] != b'\n' && len + TORN.len() as u64 <= self.limit {
            file.write_all(TORN)?;
            self.storage.torn_separated += 1;
            return Ok(len + TORN.len() as u64);
        }
        Ok(len)
    }

    #[allow(clippy::too_many_arguments)]
    fn append(
        &mut self,
        file: &mut impl Write,
        mut len: u64,
        session: u64,
        event: Event,
        timestamp: u64,
        fields: Value,
        subsystem: Option<&str>,
    ) -> io::Result<u64> {
        let prior = if len != 0 && (self.check_cap || event == Event::StartupBegin) {
            self.tail()?
        } else {
            None
        };
        self.check_cap = false;
        if len == 0 {
            self.capped = false;
            let header = header();
            if header.len() as u64 + RESERVE >= self.limit {
                self.capped = true;
                return Ok(len);
            }
            file.write_all(header.as_bytes())?;
            len += header.len() as u64;
            if event != Event::StartupBegin {
                let recreated = row(session, Event::LogRecreated, timestamp, Value::Null, None)?;
                file.write_all(&recreated)?;
                len += recreated.len() as u64;
            }
        } else if self.capped
            || prior
                .as_ref()
                .is_some_and(|last| last["event"] == "LOG_LIMIT_REACHED")
        {
            self.capped = true;
            return Ok(len);
        } else if event == Event::StartupBegin
            && !prior.as_ref().is_some_and(|last| {
                last["build_commit"] == COMMIT
                    && last["product_version"] == crate::branding::VERSION
            })
        {
            let boundary = format!("\n```\n\n### Build changed\n\n{}```jsonl\n", identity());
            if len + boundary.len() as u64 <= self.limit.saturating_sub(RESERVE) {
                file.write_all(boundary.as_bytes())?;
                len += boundary.len() as u64;
            }
        }
        let row = row(session, event, timestamp, fields, subsystem)?;
        if len.saturating_add(row.len() as u64) > self.limit.saturating_sub(RESERVE) {
            self.capped = true;
            let marker = self::row(
                session,
                Event::LogLimitReached,
                timestamp,
                json!({"limit_bytes":self.limit, "coverage":"partial", "reason":"file_cap", "subsequent_events":"not_collected_until_recreated"}),
                None,
            )?;
            if len + marker.len() as u64 <= self.limit {
                file.write_all(&marker)?;
                len += marker.len() as u64;
            }
            return Ok(len);
        }
        file.write_all(&row)?;
        Ok(len + row.len() as u64)
    }
}

fn row(
    session: u64,
    event: Event,
    timestamp: u64,
    fields: Value,
    subsystem: Option<&str>,
) -> io::Result<Vec<u8>> {
    let mut out = serde_json::to_vec(&json!({
        "unix_ms":timestamp, "event":event, "session_id":format!("{session:016x}"),
        "build_commit":COMMIT, "product_version":crate::branding::VERSION,
        "subsystem":subsystem.unwrap_or_else(|| event.subsystem()), "data":fields
    }))?;
    out.push(b'\n');
    Ok(out)
}

fn identity() -> String {
    use std::fmt::Write as _;
    let mut s = format!(
        "Commit: {COMMIT}\n\nVersion: {}\n\nBuild Unix seconds: {}\n\nSource state: {}\n\nTarget: {}\n\nProfile: {}\n\nFeatures: {}\n\nRust: {}\n\nSchema: 1\n\nInstrumentation: 2\n\n",
        crate::branding::VERSION,
        env!("NHEVIO_BUILD_UNIX"),
        env!("NHEVIO_BUILD_SOURCE_STATE"),
        env!("NHEVIO_BUILD_TARGET"),
        env!("NHEVIO_BUILD_PROFILE"),
        env!("NHEVIO_BUILD_FEATURES"),
        env!("NHEVIO_BUILD_RUST")
    );
    if COMMIT != "unavailable" {
        let _ = writeln!(
            s,
            "Source references in the project repository (relative):\n"
        );
        for doc in ["RUNTIME_LOG_SPEC.md", "OBSERVABILITY_MAP.md"] {
            let _ = writeln!(s, "- `/blob/{COMMIT}/{doc}`");
        }
    }
    s
}

fn header() -> String {
    format!(
        "# Nhevio Runtime Log\n\nLocal diagnostics only. Coverage is partial. MIT OR Apache-2.0.\n\n{}\n{}\n\n## Hardware and environment\n\n{}\n\nSee RUNTIME_LOG_SPEC.md for data sources and the reasons unavailable counters are null.\n\n## Runtime Records\n\n```jsonl\n",
        identity(),
        include_str!("../docs/runtime-ai-instructions.md"),
        environment()
    )
}

fn environment() -> Value {
    let hardware = crate::performance::Hardware::read();
    json!({
        "os_family":std::env::consts::OS,"target_arch":std::env::consts::ARCH,
        "logical_processors_available":hardware.logical_processors,
        "logical_processors_system":system_logical_processors(),
        "ram_bytes":hardware.total_memory_bytes,"memory_load_pct":hardware.memory_load_percent,
        "on_ac":hardware.on_ac,"platform":platform_environment(),
        "gpu_driver_storage_codecs":null
    })
}

#[cfg(not(windows))]
fn platform_environment() -> Value {
    Value::Null
}

#[cfg(windows)]
fn platform_environment() -> Value {
    use windows_sys::Win32::{
        Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW},
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::OSVERSIONINFOW,
        },
    };
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(output: *mut OSVERSIONINFOW) -> i32;
    }
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    let mut display = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..Default::default()
    };
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: The three APIs receive initialized, writable, correctly sized structures.
    let os = (unsafe { RtlGetVersion(&mut version) } == 0).then(|| json!({
        "major":version.dwMajorVersion,"minor":version.dwMinorVersion,"build":version.dwBuildNumber
    }));
    let primary = (unsafe {
        EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut display)
    } != 0)
        .then(|| {
            json!({
                "width_px":display.dmPelsWidth,"height_px":display.dmPelsHeight,
                "refresh_hz":(display.dmDisplayFrequency > 1).then_some(display.dmDisplayFrequency)
            })
        });
    let battery_saver =
        (unsafe { GetSystemPowerStatus(&mut power) } != 0).then_some(power.SystemStatusFlag == 1);
    json!({"os":os,"primary_display":primary,"battery_saver":battery_saver,"cpu_model":cpu_model(),
        "primary_adapter_vendor":primary_adapter_vendor()})
}

#[cfg(windows)]
fn primary_adapter_vendor() -> Option<&'static str> {
    use windows_sys::Win32::Graphics::Gdi::{
        DISPLAY_DEVICE_PRIMARY_DEVICE, DISPLAY_DEVICEW, EnumDisplayDevicesW,
    };
    for index in 0..16 {
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: A null display name enumerates adapters into the sized local structure.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut device, 0) } == 0 {
            break;
        }
        if device.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
            return [(r"PCI\VEN_8086", "intel"), (r"PCI\VEN_10DE", "nvidia"), (r"PCI\VEN_1002", "amd")]
                .into_iter()
                .find_map(|(prefix, vendor)| device.DeviceID.iter().copied()
                    .take(prefix.len()).eq(prefix.encode_utf16()).then_some(vendor));
        }
    }
    None
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn cpu_model() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    if __cpuid(0x80000000).eax < 0x80000004 {
        return None;
    }
    let mut brand = Vec::with_capacity(48);
    for leaf in 0x80000002..=0x80000004 {
        let data = __cpuid(leaf);
        for word in [data.eax, data.ebx, data.ecx, data.edx] {
            brand.extend(word.to_le_bytes());
        }
    }
    let name = std::str::from_utf8(&brand)
        .ok()?
        .trim_matches(char::from(0))
        .trim();
    (!name.is_empty() && name.bytes().all(|b| b.is_ascii_graphic() || b == b' '))
        .then(|| name.to_owned())
}

#[cfg(all(windows, not(target_arch = "x86_64")))]
fn cpu_model() -> Option<String> {
    None
}

#[derive(Default, Serialize)]
struct Counters {
    private_bytes: Option<u64>,
    working_set_bytes: Option<u64>,
    private_working_set_bytes: Option<u64>,
    peak_working_set_bytes: Option<u64>,
    #[serde(skip)]
    system_commit_bytes: Option<u64>,
    #[serde(skip)]
    system_commit_limit_bytes: Option<u64>,
    handle_count: Option<u32>,
    thread_count: Option<u32>,
    cpu_100ns: Option<u64>,
    page_fault_count: Option<u32>,
    io_read_bytes: Option<u64>,
    io_write_bytes: Option<u64>,
    io_read_operations: Option<u64>,
    io_write_operations: Option<u64>,
}

#[cfg(not(windows))]
fn system_logical_processors() -> Option<u32> {
    None
}

#[cfg(windows)]
fn system_logical_processors() -> Option<u32> {
    use windows_sys::Win32::System::Threading::GetActiveProcessorCount;
    // SAFETY: ALL_PROCESSOR_GROUPS is a valid constant and this API takes no pointers.
    let logical = unsafe { GetActiveProcessorCount(0xffff) };
    (logical > 0).then_some(logical)
}

#[cfg(not(windows))]
fn process_counters() -> Counters {
    Counters::default()
}

#[cfg(windows)]
fn thread_count() -> Option<u32> {
    use windows_sys::Win32::System::{
        Diagnostics::ProcessSnapshotting::{
            PSS_CAPTURE_THREADS, PSS_QUERY_THREAD_INFORMATION, PSS_THREAD_INFORMATION,
            PssCaptureSnapshot, PssFreeSnapshot, PssQuerySnapshot,
        },
        Threading::GetCurrentProcess,
    };
    let mut snapshot = std::ptr::null_mut();
    let mut info = PSS_THREAD_INFORMATION::default();
    // SAFETY: Capture only this process without thread contexts. Release on both query outcomes.
    unsafe {
        let process = GetCurrentProcess();
        if PssCaptureSnapshot(process, PSS_CAPTURE_THREADS, 0, &mut snapshot) != 0 {
            return None;
        }
        let result = PssQuerySnapshot(
            snapshot,
            PSS_QUERY_THREAD_INFORMATION,
            std::ptr::from_mut(&mut info).cast(),
            size_of::<PSS_THREAD_INFORMATION>() as u32,
        );
        PssFreeSnapshot(process, snapshot);
        (result == 0 && info.ThreadsCaptured > 0).then_some(info.ThreadsCaptured)
    }
}

#[cfg(windows)]
fn process_counters() -> Counters {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{
            ProcessStatus::{
                K32GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION,
                PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
            },
            Threading::{
                GetCurrentProcess, GetProcessHandleCount, GetProcessIoCounters, GetProcessTimes,
                IO_COUNTERS,
            },
        },
    };
    let mut counters = Counters::default();
    let mut memory = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let mut memory_ex2 = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        PrivateWorkingSetSize: usize::MAX,
        ..Default::default()
    };
    let mut system = PERFORMANCE_INFORMATION {
        cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    let mut handles = 0;
    let mut io = IO_COUNTERS::default();
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);

    // SAFETY: The pseudo-handle is valid for this process and the output records are writable.
    unsafe {
        let process = GetCurrentProcess();
        if K32GetProcessMemoryInfo(
            process,
            (&mut memory_ex2 as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
            memory_ex2.cb,
        ) != 0
        {
            counters.private_bytes = Some(memory_ex2.PrivateUsage as u64);
            counters.working_set_bytes = Some(memory_ex2.WorkingSetSize as u64);
            counters.private_working_set_bytes = (memory_ex2.PrivateWorkingSetSize != usize::MAX)
                .then_some(memory_ex2.PrivateWorkingSetSize as u64);
            counters.peak_working_set_bytes = Some(memory_ex2.PeakWorkingSetSize as u64);
            counters.page_fault_count = Some(memory_ex2.PageFaultCount);
        } else if K32GetProcessMemoryInfo(
            process,
            (&mut memory as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            memory.cb,
        ) != 0
        {
            counters.private_bytes = Some(memory.PrivateUsage as u64);
            counters.working_set_bytes = Some(memory.WorkingSetSize as u64);
            counters.page_fault_count = Some(memory.PageFaultCount);
            counters.peak_working_set_bytes = Some(memory.PeakWorkingSetSize as u64);
        }
        if K32GetPerformanceInfo(&mut system, system.cb) != 0 {
            counters.system_commit_bytes =
                (system.CommitTotal as u64).checked_mul(system.PageSize as u64);
            counters.system_commit_limit_bytes =
                (system.CommitLimit as u64).checked_mul(system.PageSize as u64);
        }
        if GetProcessHandleCount(process, &mut handles) != 0 {
            counters.handle_count = Some(handles);
        }
        if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) != 0 {
            counters.cpu_100ns = Some(ticks(kernel).saturating_add(ticks(user)));
        }
        if GetProcessIoCounters(process, &mut io) != 0 {
            counters.io_read_bytes = Some(io.ReadTransferCount);
            counters.io_write_bytes = Some(io.WriteTransferCount);
            counters.io_read_operations = Some(io.ReadOperationCount);
            counters.io_write_operations = Some(io.WriteOperationCount);
        }
    }
    counters.thread_count = thread_count();
    counters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn full_storage_discards_failed_batch_and_allows_next_event() {
        let profile = tempfile::tempdir().unwrap();
        let mut log = LogFile::new(profile.path(), 64 * 1024);
        let mut batch = BufWriter::new(OpenOptions::new().write(true).open("/dev/full").unwrap());
        batch.write_all(b"pending diagnostic record\n").unwrap();
        log.batch = Some((batch, 26));
        log.batch_rows = 1;
        log.capped = true;

        let error = log.close_batch().unwrap_err();
        assert_eq!(error.raw_os_error(), Some(libc::ENOSPC));
        assert!(log.batch.is_none());
        assert!(!log.capped);
        assert_eq!(log.storage.flush_errors, 1);
        assert_eq!(log.storage.unconfirmed_batch_rows, 1);
        assert_eq!(log.storage.flushed_rows, 0);

        log.event(1, Event::Resume).unwrap();
        assert_eq!(log.storage.flushed_rows, 1);
        assert_eq!(log.storage.flush_errors, 1);
        let body = fs::read_to_string(&log.path).unwrap();
        assert!(body.contains("\"event\":\"RESUME\""));
        assert!(!body.contains("pending diagnostic record"));
    }

    #[test]
    #[ignore = "synthetic A/B measurement, selected explicitly by Windows CI"]
    fn runtime_log_headless_ab() {
        const CHILD: &str = "NHEVIO_HEADLESS_AB_CHILD";
        const UPDATES: u64 = 2_048;
        const MARKER: &str = "NHEVIO_RUNTIME_AB ";
        if std::env::var_os(CHILD).is_some() {
            let profile = std::env::current_dir().unwrap();
            let before = process_counters();
            let start_clock = Instant::now();
            start(&profile);
            let startup_us = micros(start_clock.elapsed());
            let active = enabled();
            let workload_clock = Instant::now();
            for iteration in 0..UPDATES {
                gui_update(Duration::from_micros(250));
                if iteration % 32 == 0 {
                    Span::begin(Operation::HistorySnapshot, None).finish(true, Some(1));
                }
            }
            let workload_us = micros(workload_clock.elapsed());
            let finish_clock = Instant::now();
            finish(true);
            let shutdown_us = micros(finish_clock.elapsed());
            let after = process_counters();
            let difference = |end: Option<u64>, start: Option<u64>| {
                end.zip(start)
                    .map(|(end, start)| i128::from(end) - i128::from(start))
            };
            let log = profile.join("logs/NHEVIO_RUNTIME.md");
            let log_bytes = fs::metadata(log).map_or(0, |meta| meta.len());
            assert_eq!(active, log_bytes > 0);
            println!(
                "\n{MARKER}{}",
                json!({
                    "enabled":active, "fixture":"headless_runtime_logger_no_renderer",
                    "counter_updates":UPDATES, "spans":UPDATES/32,
                    "startup_us":startup_us,"producer_us":workload_us,"shutdown_us":shutdown_us,
                    "process_cpu_100ns":difference(after.cpu_100ns,before.cpu_100ns),
                    "private_bytes_delta":difference(after.private_bytes,before.private_bytes),
                    "working_set_delta":difference(after.working_set_bytes,before.working_set_bytes),
                    "private_working_set_delta":difference(after.private_working_set_bytes,before.private_working_set_bytes),
                    "process_write_transfer_delta":difference(after.io_write_bytes,before.io_write_bytes),
                    "runtime_log_bytes":log_bytes
                })
            );
            return;
        }
        let binary = std::env::current_exe().unwrap();
        for enabled in [false, true, true, false, false, true] {
            let profile = tempfile::tempdir().unwrap();
            let output = std::process::Command::new(&binary)
                .args([
                    "--exact",
                    "lifecycle_diagnostics::tests::runtime_log_headless_ab",
                    "--ignored",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .env("NHEVIO_RUNTIME_LOG", if enabled { "on" } else { "off" })
                .current_dir(profile.path())
                .output()
                .unwrap();
            assert!(output.status.success());
            let stdout = String::from_utf8(output.stdout).unwrap();
            let reading = stdout
                .lines()
                .find_map(|line| line.strip_prefix(MARKER))
                .unwrap();
            let values: Value = serde_json::from_str(reading).unwrap();
            assert_eq!(values["enabled"], enabled);
            println!("\n{MARKER}{reading}");
        }
    }
}

#[cfg(test)]
mod contention;

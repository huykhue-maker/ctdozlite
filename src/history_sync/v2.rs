//! A V2 attempt owns admission, serialized imports, decoded metadata and completion.
//! Only the current handle is shared between the dispatcher and request owner.

use super::{PartitionMap, SyncV2KeysRaw, PHONE_SYNC_CANCEL};
use crate::account_manager::account_epoch;
use crate::chat::MobileSyncControlEvent as Control;
use crate::lifecycle_diagnostics::{record, Event};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::sync::{atomic::Ordering, Arc, Mutex};
use std::time::{Duration, Instant};

const PENDING_LIMIT: usize = 512;
const SEEN_LIMIT: usize = 2048;
const URL_LIMIT: usize = 16 * 1024;
const SETTLE: Duration = Duration::from_millis(1200);

/// Only a settled, error-free transfer can be acknowledged as successful.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum V2Phase {
    #[default]
    Probing,
    Waiting,
    Confirmed,
    Receiving,
    Complete,
    Partial,
    Failed,
    Rejected,
    Cancelled,
}

impl V2Phase {
    /// No further control, callback or timer can change this outcome.
    pub fn terminal(self) -> bool {
        matches!(
            self,
            Self::Complete | Self::Partial | Self::Failed | Self::Rejected | Self::Cancelled
        )
    }
}

/// Snapshot of one operation. Never contains protocol or account identifiers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct V2Progress {
    pub phase: V2Phase,
    pub inserted: usize,
    pub pending: usize,
    pub in_flight: bool,
    pub missing_metadata: bool,
}

#[derive(Default)]
struct State {
    phase: V2Phase,
    inserted: usize,
    pending: VecDeque<Batch>,
    seen: HashSet<(u8, [u8; 32])>,
    in_flight: bool,
    metadata: bool,
    pending_since: Option<Instant>,
    last_at: Option<Instant>,
    incomplete: bool,
    writing: bool,
    stopping: bool,
}

impl State {
    fn fail(&mut self) {
        if self.writing {
            self.stopping = true;
            return;
        }
        self.phase = if self.inserted == 0 {
            V2Phase::Failed
        } else {
            V2Phase::Partial
        };
    }

    fn enqueue(&mut self, kind: u8, url: &str, last: bool, now: Instant) -> Option<Event> {
        if !matches!(kind, 1 | 2) || url.trim().is_empty() || url.len() > URL_LIMIT {
            self.fail();
            return Some(Event::SyncV2BatchFailed);
        }
        let key = (kind, Sha256::digest(url.as_bytes()).into());
        if self.seen.contains(&key) {
            // A duplicate can carry the final marker for an already admitted batch.
            if kind == 1 && last && self.last_at.is_none() {
                self.last_at = Some(now);
            }
            return None;
        }
        if self.pending.len() >= PENDING_LIMIT || self.seen.len() >= SEEN_LIMIT {
            self.fail();
            return Some(if self.pending.len() >= PENDING_LIMIT {
                Event::SyncV2QueueFull
            } else {
                Event::SyncV2TrackingFull
            });
        }
        self.seen.insert(key);
        if kind == 1 && !self.metadata {
            self.pending_since.get_or_insert(now);
        }
        if (kind == 1 && last) || self.last_at.is_some() {
            self.last_at = Some(now);
        }
        self.phase = V2Phase::Receiving;
        self.pending.push_back(Batch {
            url: url.to_owned(),
            metadata: kind == 2,
        });
        None
    }
}

struct Batch {
    url: String,
    metadata: bool,
}

/// Shared by producers only for the lifetime of a single request.
pub struct V2Attempt {
    id: String,
    epoch: u64,
    state: Mutex<State>,
    pub(super) keys: Option<SyncV2KeysRaw>,
    pub(super) partitions: PartitionMap,
    pub(super) session: Mutex<Option<(String, Vec<u8>)>>,
}

impl V2Attempt {
    /// Isolated operation with no service keys or request dispatch.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            epoch: account_epoch(),
            state: Mutex::default(),
            keys: None,
            partitions: PartitionMap::default(),
            session: Mutex::default(),
        }
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if !state.phase.terminal()
            && (self.epoch != account_epoch() || PHONE_SYNC_CANCEL.load(Ordering::Acquire))
        {
            state.phase = V2Phase::Cancelled;
        }
        state
    }

    /// Only matching controls can advance an operation. Status copy is never parsed.
    pub fn accept(&self, control: &Control) -> bool {
        use V2Phase::*;
        let Some(id) = control.v2_id() else {
            return false;
        };
        if id.trim().is_empty() || id != self.id {
            record(if id.trim().is_empty() {
                Event::SyncCorrelationMissing
            } else {
                Event::SyncV2StaleControl
            });
            return false;
        }
        let mut state = self.lock();
        if state.phase.terminal() || state.stopping {
            return false;
        }
        let now = Instant::now();
        let mut event = None;
        match control {
            Control::SyncV2Batch {
                url,
                batch_type,
                is_last,
                ..
            } => event = state.enqueue(*batch_type, url, *is_last, now),
            Control::SyncV2EmptyDone { .. } => {
                state.phase = Receiving;
                state.last_at.get_or_insert(now);
            }
            Control::SyncV2Error { is_last, .. } => {
                state.incomplete = true;
                event = Some(Event::SyncV2TransferError);
                if *is_last {
                    state.fail();
                } else {
                    state.phase = Receiving;
                }
            }
            Control::UserRejected { .. } => state.phase = Rejected,
            Control::UserConfirmed { .. } if state.phase != Receiving => state.phase = Confirmed,
            _ if state.phase == Probing => state.phase = Waiting,
            _ => {}
        }
        drop(state);
        if let Some(event) = event {
            record(event);
        }
        true
    }

    /// A single worker drains metadata before messages. No mutex is held during I/O.
    pub fn next(self: &Arc<Self>) -> Option<V2Work> {
        let mut state = self.lock();
        if state.in_flight || state.phase.terminal() {
            return None;
        }
        let index = if state.metadata {
            0
        } else {
            state.pending.iter().position(|b| b.metadata)?
        };
        let batch = state.pending.remove(index)?;
        state.in_flight = true;
        Some(V2Work {
            owner: self.clone(),
            batch,
            finished: false,
        })
    }

    /// Publish a committed transaction before a concurrent failure is classified.
    /// Admission and the driver share short state transitions only, never a SQLite lock.
    pub fn commit_chunk(
        &self,
        write: impl FnOnce() -> anyhow::Result<usize>,
    ) -> anyhow::Result<usize> {
        {
            let mut state = self.lock();
            anyhow::ensure!(
                !state.writing && !state.stopping && !state.phase.terminal(),
                "Đã dừng đồng bộ V2."
            );
            state.writing = true;
        }
        let result = write();
        let mut state = self.lock();
        state.writing = false;
        if let Ok(count) = result {
            state.inserted = state.inserted.saturating_add(count);
        }
        if !state.phase.terminal() && (state.stopping || result.is_err()) {
            state.fail();
        }
        result
    }

    pub(super) fn busy(&self) -> bool {
        self.lock().in_flight
    }

    /// Evaluate the existing settle and missing-metadata windows atomically with admission.
    pub fn progress(&self, now: Instant) -> V2Progress {
        let mut state = self.lock();
        if !state.phase.terminal()
            && !state.writing
            && !state.in_flight
            && state.pending.is_empty()
            && state
                .last_at
                .is_some_and(|t| now.saturating_duration_since(t) >= SETTLE)
        {
            if state.incomplete {
                state.fail();
            } else {
                state.phase = V2Phase::Complete;
            }
        }
        V2Progress {
            phase: state.phase,
            inserted: state.inserted,
            pending: state.pending.len(),
            in_flight: state.in_flight,
            missing_metadata: !state.incomplete
                && !state.phase.terminal()
                && !state.in_flight
                && !state.metadata
                && !state.pending.iter().any(|b| b.metadata)
                && state
                    .pending_since
                    .is_some_and(|t| now.saturating_duration_since(t) >= Duration::from_secs(12)),
        }
    }

    // Recheck under the same lock as ingress before abandoning a silent attempt.
    fn abandon(&self, metadata: bool) -> bool {
        let mut state = self.lock();
        if state.phase.terminal() || state.in_flight || state.incomplete || state.inserted != 0 {
            return false;
        }
        let changed = if metadata {
            state.metadata
                || state.pending_since.is_none()
                || state.pending.iter().any(|b| b.metadata)
        } else {
            state.phase != V2Phase::Probing
        };
        if changed {
            return false;
        }
        state.phase = V2Phase::Cancelled;
        true
    }

    /// Stop new and queued work, leaving any earlier terminal result intact.
    pub fn cancel(&self) {
        let mut state = self.lock();
        if !state.phase.terminal() {
            state.phase = V2Phase::Cancelled;
        }
    }

    pub(super) fn fail(&self) {
        let mut state = self.lock();
        if !state.phase.terminal() {
            state.fail();
        }
    }

    pub(super) fn live(&self) -> bool {
        !self.lock().phase.terminal()
    }
}

/// RAII owner of a single import. Dropping an unfinished job fails only its own attempt.
pub struct V2Work {
    owner: Arc<V2Attempt>,
    batch: Batch,
    finished: bool,
}

impl V2Work {
    /// Metadata must be decrypted before any dependent message.
    pub fn metadata(&self) -> bool {
        self.batch.metadata
    }
    /// The URL is consumed by the downloader only.
    pub fn url(&self) -> &str {
        &self.batch.url
    }
    /// Release the worker slot and latch the result before checking for further work.
    pub fn finish(mut self, success: bool) {
        self.finished = true;
        self.release(success);
    }
    fn release(&self, success: bool) {
        let mut state = self.owner.lock();
        state.in_flight = false;
        state.writing = false;
        if state.phase.terminal() {
            return;
        }
        if !success {
            state.fail();
            drop(state);
            record(Event::SyncV2BatchFailed);
        } else {
            if self.batch.metadata {
                state.metadata = true;
                state.pending_since = None;
            }
            if state.last_at.is_some() {
                state.last_at = Some(Instant::now());
            }
        }
    }
}
impl Drop for V2Work {
    fn drop(&mut self) {
        if !self.finished {
            self.release(false);
        }
    }
}

static CURRENT: Mutex<Option<Arc<V2Attempt>>> = Mutex::new(None);

pub(super) fn install(
    id: &str,
    keys: SyncV2KeysRaw,
    partitions: PartitionMap,
) -> anyhow::Result<()> {
    let mut attempt = V2Attempt::new(id);
    attempt.keys = Some(keys);
    attempt.partitions = partitions;
    let mut slot = CURRENT
        .lock()
        .map_err(|_| anyhow::anyhow!("Không mở được đồng bộ V2."))?;
    let old = slot.replace(Arc::new(attempt));
    drop(slot);
    if let Some(old) = old {
        old.cancel();
    }
    Ok(())
}

pub(crate) fn current() -> Option<Arc<V2Attempt>> {
    CURRENT.lock().ok()?.clone()
}

pub(super) fn retire(owner: &Arc<V2Attempt>) {
    owner.cancel();
    if let Ok(mut slot) = CURRENT.lock() {
        if slot.as_ref().is_some_and(|v| Arc::ptr_eq(v, owner)) {
            *slot = None;
        }
    }
}

impl V2Progress {
    /// Only the settled Complete variant is eligible for a success acknowledgement.
    pub fn result(self) -> Result<usize, String> {
        match self.phase {
            V2Phase::Complete if self.pending != 0 || self.in_flight || self.missing_metadata => {
                use crate::lifecycle_diagnostics::{Check, Finding};
                Check::V2Completion {
                    pending: self.pending,
                    in_flight: self.in_flight,
                    missing_metadata: self.missing_metadata,
                }.emit(Finding::Incomplete, None);
                Err("Đồng bộ V2 còn công việc chưa xử lý.".into())
            }
            V2Phase::Complete => Ok(self.inserted),
            V2Phase::Partial => Err(format!(
                "Đồng bộ V2 chưa đầy đủ. Đã lưu {} tin mới.",
                self.inserted
            )),
            V2Phase::Rejected => Err("Bạn đã từ chối đồng bộ trên điện thoại.".into()),
            V2Phase::Cancelled => Err("Đã dừng đồng bộ V2.".into()),
            _ => Err("Đồng bộ V2 thất bại. Chưa xác nhận đủ dữ liệu.".into()),
        }
    }
}

struct Request(Arc<V2Attempt>);

impl Drop for Request {
    fn drop(&mut self) {
        retire(&self.0);
    }
}

async fn dispatch(
    s: &crate::session::Session,
    id: &str,
    partitions: &[String],
) -> anyhow::Result<bool> {
    use crate::chat;
    if chat::send_sync_v2_request_with_queries(s, id, partitions)? {
        return Ok(true);
    }
    let req_id = format!("req_12888_{}", crate::login::unix_now());
    let payload = chat::build_sync_v2_payload(s, id, partitions)?;
    let response = chat::request_phone_sync_v2_http(s, &req_id, &payload).await?;
    Ok(response
        .get("error_code")
        .and_then(serde_json::Value::as_i64)
        == Some(0))
}

pub(super) async fn run(
    s: &crate::session::Session,
    partitions: &[String],
    epoch: u64,
    progress: &mut impl FnMut(f32, String),
) -> Option<V2Progress> {
    use crate::socket::*;
    use V2Phase::*;
    for retry in [false, true] {
        if epoch != account_epoch() || PHONE_SYNC_CANCEL.load(Ordering::Acquire) {
            return Some(V2Progress {
                phase: Cancelled,
                ..Default::default()
            });
        }
        let Ok(id) = crate::chat::wake_phone_sync_v2(s).await else {
            record(Event::SyncV2InitFailed);
            return retry.then_some(V2Progress {
                phase: Failed,
                ..Default::default()
            });
        };
        let Some(owner) = current().filter(|v| v.id() == id && v.epoch == epoch) else {
            return Some(V2Progress {
                phase: Cancelled,
                ..Default::default()
            });
        };
        let _request = Request(owner.clone());
        let dispatched = dispatch(s, &id, partitions).await.unwrap_or(false);
        if !dispatched {
            record(Event::SyncV2DispatchFailed);
            owner.fail();
        }
        let start = Instant::now();
        let mut receiving = None;
        let mut previous = (Probing, 0);
        loop {
            let now = Instant::now();
            let status = owner.progress(now);
            if epoch != account_epoch() {
                return Some(V2Progress {
                    phase: Cancelled,
                    ..Default::default()
                });
            }
            if status.phase.terminal() {
                let reason = match status.phase {
                    Complete => SYNC_DISPOSE_SUCCESS,
                    Cancelled | Rejected => {
                        record(Event::SyncV2Cancelled);
                        SYNC_DISPOSE_USER_CANCEL
                    }
                    _ => {
                        record(if status.phase == Partial {
                            Event::SyncV2Partial
                        } else {
                            Event::SyncV2Failed
                        });
                        SYNC_DISPOSE_ERROR
                    }
                };
                if dispatched {
                    send_sync_ack_delete(&id, reason);
                }
                return Some(status);
            }
            if status.phase == Probing
                && !retry
                && start.elapsed() >= Duration::from_secs(10)
                && owner.abandon(false)
            {
                record(Event::SyncV2NoResponse);
                send_sync_ack_delete(&id, SYNC_DISPOSE_OUTDATED);
                return None;
            }
            if status.missing_metadata && !retry {
                if !owner.abandon(true) {
                    continue;
                }
                record(Event::SyncV2MetadataRetry);
                send_sync_ack_delete(&id, SYNC_DISPOSE_OUTDATED);
                break;
            }
            if matches!(status.phase, Confirmed | Receiving) {
                receiving.get_or_insert(now);
            }
            let expired = if retry {
                start.elapsed() >= Duration::from_secs(120)
            } else if let Some(confirmed) = receiving {
                confirmed.elapsed() >= Duration::from_secs(180)
            } else {
                start.elapsed() >= Duration::from_secs(90)
            };
            if expired || status.missing_metadata {
                if receiving.is_none() {
                    record(Event::SyncConfirmationTimeout);
                }
                owner.fail();
            } else if previous != (status.phase, status.inserted) {
                previous = (status.phase, status.inserted);
                match status.phase {
                    Waiting => progress(0.15, "Đang chờ xác nhận trên điện thoại…".into()),
                    Confirmed => progress(0.50, "Điện thoại đã xác nhận đồng bộ V2.".into()),
                    Receiving => progress(
                        0.70,
                        format!("Đang nhận dữ liệu V2. Đã lưu {} tin mới.", status.inserted),
                    ),
                    _ => {}
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }
    Some(V2Progress {
        phase: Failed,
        ..Default::default()
    })
}

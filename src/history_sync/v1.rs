//! A V1 request owns the sole receiver. Controls captured at ingress cannot
//! complete a later attempt even when it reuses the same RSA identity.

use super::{record, Duration, Event, PHONE_SYNC_CANCEL};
use crate::account_manager::account_epoch;
use crate::chat::{MobileSyncControlEvent, MobileSyncV1Status};
use std::sync::{atomic::Ordering, Arc, Mutex, Weak};
use tokio::sync::watch;

static CURRENT: Mutex<Weak<V1Control>> = Mutex::new(Weak::new());

/// Local progress, independent of the translated status text and V2 counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V1Progress {
    Waiting,
    Confirmed,
    Importing,
    Rejected,
    TransferFailed(i64),
    PackageFailed(String, usize),
    Imported(usize),
    Cancelled,
}

/// Delivery endpoint captured before spawning a worker.
pub struct V1Control {
    epoch: u64,
    progress: watch::Sender<V1Progress>,
}

/// The receiver closes on all exits, including task cancellation.
pub struct V1Request {
    control: Arc<V1Control>,
    progress: watch::Receiver<V1Progress>,
}

impl V1Request {
    /// Create an isolated request without registering it for live controls.
    pub fn new() -> Self {
        let (tx, rx) = watch::channel(V1Progress::Waiting);
        Self {
            control: Arc::new(V1Control {
                epoch: account_epoch(),
                progress: tx,
            }),
            progress: rx,
        }
    }

    pub(super) fn register() -> Self {
        let request = Self::new();
        if let Ok(mut slot) = CURRENT.lock() {
            *slot = Arc::downgrade(&request.control);
        }
        request
    }

    /// Capture the endpoint for this request only.
    pub fn control(&self) -> Arc<V1Control> {
        self.control.clone()
    }

    /// Read the latest state without holding a lock across worker callbacks.
    pub fn progress(&self) -> V1Progress {
        self.progress.borrow().clone()
    }

    pub(super) async fn wait(mut self, on_progress: &mut impl FnMut(f32, String)) -> V1Progress {
        use V1Progress::*;
        let mut confirmed = false;
        let mut deadline = tokio::time::Instant::now() + Duration::from_secs(90);
        loop {
            if !self.control.is_current() {
                return Cancelled;
            }
            let state = self.progress.borrow_and_update().clone();
            match state {
                Waiting => {}
                Confirmed | Importing => {
                    if !confirmed {
                        confirmed = true;
                        deadline = tokio::time::Instant::now() + Duration::from_secs(180);
                    }
                    if state == Importing {
                        on_progress(0.70, "Đang tải và giải mã gói đồng bộ V1…".into());
                    } else {
                        on_progress(
                            0.50,
                            "Điện thoại đã xác nhận. Đang chờ gói tin nhắn…".into(),
                        );
                    }
                }
                terminal => return terminal,
            }
            if tokio::time::Instant::now() >= deadline {
                if !confirmed {
                    record(Event::SyncConfirmationTimeout);
                }
                return state;
            }
            tokio::select! {
                _ = self.progress.changed() => {},
                _ = tokio::time::sleep(Duration::from_millis(500)) => {},
            }
        }
    }
}

impl Default for V1Request {
    fn default() -> Self {
        Self::new()
    }
}

impl V1Control {
    /// Return a handle only while a live V1 request owns its receiver.
    pub fn capture() -> Option<Arc<Self>> {
        CURRENT.lock().ok()?.upgrade().filter(|c| c.is_current())
    }

    pub(super) fn reset() {
        if let Ok(mut slot) = CURRENT.lock() {
            if let Some(old) = std::mem::take(&mut *slot).upgrade() {
                old.progress.send_replace(V1Progress::Cancelled);
            }
        }
    }

    fn is_current(&self) -> bool {
        !self.progress.is_closed()
            && self.epoch == account_epoch()
            && !PHONE_SYNC_CANCEL.load(Ordering::Acquire)
    }

    /// Admit one package and one terminal result. Late errors cannot interrupt
    /// an already delivered package or replace an earlier transfer failure.
    pub fn advance(&self, next: V1Progress) -> bool {
        use V1Progress::*;
        self.progress.send_if_modified(|state| {
            if !self.is_current()
                || !matches!(
                    (&*state, &next),
                    (Waiting, Confirmed)
                        | (
                            Waiting | Confirmed,
                            Importing | Rejected | TransferFailed(_)
                        )
                        | (Importing, Imported(_) | PackageFailed(_, _))
                )
            {
                return false;
            }
            *state = next;
            true
        })
    }

    /// Unscoped positive feedback cannot establish confirmation. Honor a refusal.
    pub fn feedback(&self, event: &MobileSyncControlEvent) {
        match event {
            MobileSyncControlEvent::UserConfirmed { v2_id: None } => {
                record(Event::SyncCorrelationMissing);
            }
            MobileSyncControlEvent::UserRejected { v2_id: None } => {
                self.advance(V1Progress::Rejected);
            }
            _ => {}
        }
    }

    /// Only a matching transfer error is terminal. Active and idle are hints.
    pub fn transfer_error(&self, event: &MobileSyncControlEvent, pc: &str, key: &str) -> bool {
        let MobileSyncControlEvent::SyncV1Status {
            pc_name,
            public_key,
            status: MobileSyncV1Status::Failed(code),
        } = event
        else {
            return false;
        };
        pc_name == pc && public_key == key && self.advance(V1Progress::TransferFailed(*code))
    }

    pub(crate) async fn closed(&self) {
        self.progress.closed().await;
    }
}

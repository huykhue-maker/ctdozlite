//! A V1 request owns the sole receiver. Controls captured at ingress cannot
//! complete a later attempt even when it reuses the same RSA identity.

use super::{record, Duration, Event, PHONE_SYNC_CANCEL};
use crate::account_manager::account_epoch;
use crate::chat::{MobileSyncControlEvent, MobileSyncV1Status};
use std::sync::{atomic::Ordering, Arc, Mutex, OnceLock, Weak};
use tokio::sync::watch;
use tokio::time::Instant;

const CONFIRM_WAIT: Duration = Duration::from_secs(90);
const PACKAGE_WAIT: Duration = Duration::from_secs(180);

static CURRENT: Mutex<Weak<V1Control>> = Mutex::new(Weak::new());

/// Local progress, independent of the translated status text and V2 counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V1Progress {
    Waiting,
    PreparationTimedOut,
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
    // A timing hint only. Never use it as authorization or as proof of success.
    preparation_hint: OnceLock<Instant>,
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
                preparation_hint: OnceLock::new(),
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
        let started = Instant::now();
        let mut deadline = started + CONFIRM_WAIT;
        let mut preparing = false;
        loop {
            if !self.control.is_current() {
                return Cancelled;
            }
            let state = self.progress.borrow_and_update().clone();
            match state {
                Waiting => {
                    if !preparing {
                        if let Some(end) = self.control.preparation_deadline(started) {
                            preparing = true;
                            deadline = end;
                            record(Event::SyncV1PreparationWait);
                            on_progress(
                                0.40,
                                "Đang chờ gói V1. Nếu đã đồng ý trên điện thoại, hãy giữ Zalo mở trong lúc chuẩn bị.".into(),
                            );
                        }
                    }
                }
                Confirmed | Importing => {
                    if !confirmed {
                        confirmed = true;
                        deadline = Instant::now() + PACKAGE_WAIT;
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
            if Instant::now() >= deadline {
                if preparing && !confirmed {
                    record(Event::SyncV1PreparationTimeout);
                    return PreparationTimedOut;
                }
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
    fn preparation_deadline(&self, started: Instant) -> Option<Instant> {
        let hint = *self.preparation_hint.get()?;
        (hint <= started + CONFIRM_WAIT).then(|| started.max(hint) + PACKAGE_WAIT)
    }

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
                if self.is_current() && *self.progress.borrow() == V1Progress::Waiting {
                    self.preparation_hint.get_or_init(Instant::now);
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_hint_keeps_wait_open_once_without_confirming() {
        let request = V1Request::new();
        let control = request.control();
        let started = Instant::now();
        control.feedback(&MobileSyncControlEvent::UserConfirmed { v2_id: Some("old".into()) });
        control.feedback(&MobileSyncControlEvent::MobileBusyRestoring { v2_id: None });
        assert_eq!(control.preparation_deadline(started), None);
        let hint = MobileSyncControlEvent::UserConfirmed { v2_id: None };
        control.feedback(&hint);
        let deadline = control.preparation_deadline(started).unwrap();
        assert!(deadline > started + Duration::from_secs(91));
        assert!(deadline <= started + CONFIRM_WAIT + PACKAGE_WAIT);
        control.feedback(&hint);
        assert_eq!(control.preparation_deadline(started), Some(deadline));
        assert_eq!(request.progress(), V1Progress::Waiting);
        assert!(!control.advance(V1Progress::Imported(1)));
        control.feedback(&MobileSyncControlEvent::UserRejected { v2_id: None });
        assert_eq!(request.progress(), V1Progress::Rejected);
        assert!(!control.advance(V1Progress::Importing));
        drop(request);
        let next = V1Request::new();
        assert_eq!(next.control().preparation_deadline(started), None);
    }
}

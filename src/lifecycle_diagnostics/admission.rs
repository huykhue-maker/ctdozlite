//! The GUI never waits for the writer or another producer. All counters here
//! represent attempts at this boundary, not messages or service activity.
use super::*;
use std::sync::atomic::Ordering::{Acquire, Release};

const SPILL: usize = 16;
const PRIMARY: usize = CAPACITY - SPILL;

#[derive(Default)]
pub(super) struct Admission {
    attempts: AtomicU64,
    accepted: AtomicU64,
    spill_accepted: AtomicU64,
    busy: AtomicU64,
    full: AtomicU64,
    closed: AtomicU64,
    displaced: AtomicU64,
    interval_drops: AtomicU64,
}

impl Admission {
    fn reject(&self, counter: &AtomicU64) {
        counter.fetch_add(1, Relaxed);
        self.interval_drops.fetch_add(1, Relaxed);
    }

    pub(super) fn interval_drops(&self) -> u64 {
        self.interval_drops.swap(0, Relaxed)
    }

    pub(super) fn snapshot(&self) -> Value {
        json!({
            "attempts": self.attempts.load(Relaxed),
            "admitted": self.accepted.load(Relaxed),
            "via_reserve": self.spill_accepted.load(Relaxed),
            "rejected_busy": self.busy.load(Relaxed),
            "rejected_full": self.full.load(Relaxed),
            "rejected_closed": self.closed.load(Relaxed),
            "displaced": self.displaced.load(Relaxed)
        })
    }
}

impl Pending {
    fn priority(&self) -> u8 {
        if self.event.critical() {
            return 3;
        }
        if self.work.is_some_and(|w| !w.ok) {
            return 2;
        }
        match self.evidence {
            Some(
                Evidence::Check { finding, .. }
                | Evidence::Roster { finding, .. }
                | Evidence::Unavailable { finding, .. },
            ) => match finding {
                Finding::Failed
                | Finding::Conflict
                | Finding::CountMismatch
                | Finding::LoadedExceedsTotal
                | Finding::OutOfOrder
                | Finding::Incomplete => 2,
                _ => 1,
            },
            None => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rejection {
    Closed,
    Busy,
    Full,
}

impl Runtime {
    pub(super) fn new(session: u64) -> Self {
        Self {
            session,
            started: Instant::now(),
            queue: Mutex::new(VecDeque::with_capacity(PRIMARY)),
            reserve: Mutex::new(VecDeque::with_capacity(SPILL)),
            reserve_ready: AtomicBool::new(false),
            worker: OnceLock::new(),
            done: Mutex::new(()),
            wake: Condvar::new(),
            admission: Admission::default(),
            shutdown: AtomicBool::new(false),
            timed_out: AtomicBool::new(false),
            output_failed: AtomicBool::new(false),
            capped: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            idle: AtomicBool::new(false),
            profile: AtomicU64::new(0),
            terminal: OnceLock::new(),
        }
    }

    pub(super) fn signal(&self) {
        // A permit survives the gap between checking both lanes and parking.
        if let Some(worker) = self.worker.get() {
            worker.unpark();
        }
    }

    pub(super) fn admit(&self, event: Event, work: Option<Work>, evidence: Option<Evidence>) {
        let stats = &self.admission;
        let entry = Pending {
            sequence: stats.attempts.fetch_add(1, Relaxed) + 1,
            timestamp: unix_ms(),
            elapsed_us: micros(self.started.elapsed()),
            event,
            work,
            evidence,
        };
        let result = self.push(entry, false).or_else(|reason| {
            if entry.priority() > 0 && reason != Rejection::Closed {
                self.push(entry, true)
            } else {
                Err(reason)
            }
        });
        if let Err(reason) = result {
            stats.reject(match reason {
                Rejection::Closed => &stats.closed,
                Rejection::Full => &stats.full,
                Rejection::Busy => &stats.busy,
            });
        }
    }

    fn push(&self, entry: Pending, spill: bool) -> Result<(), Rejection> {
        let stats = &self.admission;
        let (lane, capacity) = if spill {
            (&self.reserve, SPILL)
        } else {
            (&self.queue, PRIMARY)
        };
        let mut lane = lane.try_lock().map_err(|_| Rejection::Busy)?;
        // Check inside the selected lane: after close the writer takes each
        // lock once more, so an accepted record cannot land behind its drain.
        if self.shutdown.load(Acquire) || self.stopped.load(Acquire) {
            return Err(Rejection::Closed);
        }
        if lane.len() >= capacity {
            let priority = entry.priority();
            if priority == 0 {
                return Err(Rejection::Full);
            }
            let index = lane
                .iter()
                .enumerate()
                .min_by_key(|(_, row)| row.priority())
                .filter(|(_, row)| row.priority() < priority)
                .map(|(index, _)| index)
                .ok_or(Rejection::Full)?;
            lane.remove(index);
            stats.reject(&stats.displaced);
        }
        let wake = lane.is_empty() || entry.event.critical();
        lane.push_back(entry);
        stats.accepted.fetch_add(1, Relaxed);
        if spill {
            stats.spill_accepted.fetch_add(1, Relaxed);
            self.reserve_ready.store(true, Release);
        }
        drop(lane);
        if wake {
            self.signal();
        }
        Ok(())
    }

    pub(super) fn drain_reserve(&self, batch: &mut Vec<Pending>, stopping: bool) {
        if stopping || self.reserve_ready.load(Acquire) {
            let mut spill = self.reserve.lock().unwrap_or_else(|e| e.into_inner());
            batch.extend(spill.drain(..));
            self.reserve_ready.store(false, Release);
            drop(spill);
            batch.sort_unstable_by_key(|entry| entry.sequence);
        }
    }
}

// Wake the bounded shutdown waiter even if the writer unwinds.
pub(super) struct OnStop<'a>(pub(super) &'a Runtime);

impl Drop for OnStop<'_> {
    fn drop(&mut self) {
        let _guard = self.0.done.lock().unwrap_or_else(|e| e.into_inner());
        self.0.stopped.store(true, Release);
        self.0.wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_full_displaced_and_closed_are_disjoint() {
        let rt = Runtime::new(7);
        let normal = rt.queue.lock().unwrap();
        rt.admit(Event::Resume, None, None);
        let reserve = rt.reserve.lock().unwrap();
        rt.admit(Event::PanicObserved, None, None);
        drop(reserve);
        drop(normal);
        for _ in 0..PRIMARY {
            rt.admit(Event::Resume, None, None);
        }
        rt.admit(Event::Resume, None, None);
        rt.admit(Event::LoginFailed, None, None);
        assert_eq!(rt.queue.lock().unwrap().len(), PRIMARY);
        rt.shutdown.store(true, Release);
        rt.admit(Event::PanicObserved, None, None);
        assert_eq!(
            rt.admission.snapshot(),
            json!({
                "attempts":PRIMARY+5, "admitted":PRIMARY+1, "via_reserve":0,
                "rejected_busy":2,"rejected_full":1,"rejected_closed":1,"displaced":1
            })
        );
        assert_eq!(rt.admission.interval_drops(), 5);
        assert_eq!(rt.admission.interval_drops(), 0);
    }

    #[test]
    fn saturated_evidence_does_not_erase_failed_snapshot_or_panic() {
        let rt = Runtime::new(1);
        let finding = |finding| {
            Some(Evidence::Check {
                id: 42,
                finding,
                observation: Check::SnapshotWrite,
            })
        };
        for _ in 0..CAPACITY {
            rt.admit(Event::FunctionalCheck, None, finding(Finding::Consistent));
        }
        rt.admit(Event::FunctionalCheck, None, finding(Finding::Failed));
        rt.admit(Event::PanicObserved, None, None);
        rt.admit(Event::FunctionalCheck, None, finding(Finding::Consistent));
        assert!(rt.reserve_ready.load(Acquire));
        let mut rows: Vec<_> = rt.queue.lock().unwrap().drain(..).collect();
        rt.drain_reserve(&mut rows, false);
        assert_eq!(rows.len(), CAPACITY);
        assert!(rows.iter().any(|p| p.priority() == 2));
        assert!(rows.iter().any(|p| p.event == Event::PanicObserved));
        assert_eq!(rt.admission.snapshot()["displaced"], 2);
        assert_eq!(rt.admission.snapshot()["rejected_full"], 1);
    }
}

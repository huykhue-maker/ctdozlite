//! Account for media processes from spawn through reap, including blocked pipe I/O.

use std::{
    process::{Child, Command, ExitStatus},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicUsize = AtomicUsize::new(0);
static REAPED: AtomicUsize = AtomicUsize::new(0);
static CANCELLED: AtomicUsize = AtomicUsize::new(0);
static TIMEOUTS: AtomicUsize = AtomicUsize::new(0);
const CHECK_INTERVAL: Duration = Duration::from_millis(50);

pub(crate) fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::SeqCst);
}

pub(crate) fn is_shutting_down() -> bool {
    SHUTDOWN.load(Ordering::Acquire)
}

pub(crate) fn is_idle() -> bool {
    active_count() == 0 && live_count() == 0
}

pub(crate) fn live_count() -> usize {
    LIVE.load(Ordering::Acquire)
}

/// Includes reservations that are currently inside OS process creation.
pub(crate) fn active_count() -> usize {
    ACTIVE.load(Ordering::SeqCst)
}

/// Process-local totals for started, reaped, cancelled and timed-out children.
pub(crate) fn totals() -> [usize; 4] {
    [&STARTED, &REAPED, &CANCELLED, &TIMEOUTS].map(|v| v.load(Ordering::Relaxed))
}

/// A direct child with a reservation acquired before racing application shutdown.
pub(crate) struct MediaChild {
    pub(crate) process: Child,
}

impl MediaChild {
    /// Reject late work and include an in-flight spawn in the shutdown barrier.
    pub(crate) fn spawn(command: &mut Command) -> std::io::Result<Self> {
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        if SHUTDOWN.load(Ordering::SeqCst) {
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        match command.spawn() {
            Ok(process) => {
                STARTED.fetch_add(1, Ordering::Relaxed);
                Ok(Self { process })
            }
            Err(error) => {
                ACTIVE.fetch_sub(1, Ordering::SeqCst);
                Err(error)
            }
        }
    }

    /// Close the child's pipe ends on cancellation before the caller joins I/O helpers.
    pub(crate) fn wait_bounded(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            match self.process.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if is_shutting_down() => {
                    CANCELLED.fetch_add(1, Ordering::Relaxed);
                }
                Ok(None) if start.elapsed() >= timeout => {
                    TIMEOUTS.fetch_add(1, Ordering::Relaxed);
                }
                Ok(None) => {
                    thread::sleep(Duration::from_millis(15));
                    continue;
                }
                Err(_) => {}
            }
            self.terminate();
            return None;
        }
    }

    fn terminate(&mut self) {
        if self.process.kill().is_ok() {
            let _ = self.process.wait();
        }
    }
}

impl Drop for MediaChild {
    fn drop(&mut self) {
        if !matches!(self.process.try_wait(), Ok(Some(_))) {
            self.terminate();
        }
        if matches!(self.process.try_wait(), Ok(Some(_))) {
            REAPED.fetch_add(1, Ordering::Relaxed);
            ACTIVE.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

pub(crate) struct CodecProcess {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl CodecProcess {
    pub(crate) fn supervise(
        mut child: MediaChild,
        should_stop: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        let (stop, cancel) = mpsc::channel();
        LIVE.fetch_add(1, Ordering::AcqRel);
        let worker = thread::spawn(move || {
            loop {
                if child.process.try_wait().is_ok_and(|status| status.is_some()) {
                    break;
                }
                if is_shutting_down()
                    || should_stop()
                    || cancel.recv_timeout(CHECK_INTERVAL) != Err(RecvTimeoutError::Timeout)
                {
                    CANCELLED.fetch_add(1, Ordering::Relaxed);
                    break;
                }
            }
            drop(child);
            LIVE.fetch_sub(1, Ordering::AcqRel);
        });
        Self {
            stop,
            worker: Some(worker),
        }
    }
}

impl Drop for CodecProcess {
    fn drop(&mut self) {
        // A naturally exited child has already closed the receiving end.
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

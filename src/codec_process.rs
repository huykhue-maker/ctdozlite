//! Owns a streaming codec child while its pipes can block on other threads.

use std::{
    process::Child,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

static SHUTDOWN: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicUsize = AtomicUsize::new(0);
const CHECK_INTERVAL: Duration = Duration::from_millis(50);

pub(crate) fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::Release);
}

pub(crate) fn is_shutting_down() -> bool {
    SHUTDOWN.load(Ordering::Acquire)
}

pub(crate) fn is_idle() -> bool {
    live_count() == 0
}

pub(crate) fn live_count() -> usize {
    LIVE.load(Ordering::Acquire)
}

pub(crate) struct CodecProcess {
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl CodecProcess {
    pub(crate) fn supervise(
        mut child: Child,
        should_stop: impl Fn() -> bool + Send + 'static,
    ) -> Self {
        let (stop, cancel) = mpsc::channel();
        LIVE.fetch_add(1, Ordering::AcqRel);
        let worker = thread::spawn(move || {
            loop {
                if child.try_wait().is_ok_and(|status| status.is_some()) {
                    break;
                }
                if is_shutting_down()
                    || should_stop()
                    || cancel.recv_timeout(CHECK_INTERVAL) != Err(RecvTimeoutError::Timeout)
                {
                    // Killing the child releases its pipe ends before the owner joins pipe readers.
                    if child.kill().is_ok() {
                        let _ = child.wait();
                    } else {
                        let _ = child.try_wait();
                    }
                    break;
                }
            }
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

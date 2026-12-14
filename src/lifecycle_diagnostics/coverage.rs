//! Session totals remain in writer memory across I/O failures and cap recovery.
//! A successful flush is not an fsync. A partial write cannot tell us how many
//! preceding rows reached disk, so report a separate upper bound, never replay.
use super::*;

#[derive(Default, Serialize)]
pub(super) struct Storage {
    pub(super) failed_writes: u64,
    pub(super) flush_errors: u64,
    pub(super) unconfirmed_batch_rows: u64,
    pub(super) flushed_rows: u64,
    pub(super) capped_rows: u64,
    pub(super) tail_errors: u64,
    pub(super) torn_separated: u64,
}

impl Storage {
    pub(super) fn errors(&self) -> u64 {
        self.failed_writes + self.flush_errors + self.tail_errors
    }
}

#[derive(Default)]
pub(super) struct Coverage {
    drained: u64,
    findings: u64,
    failed: std::collections::BTreeMap<&'static str, u64>,
    pub(super) anomalies: u64,
}

impl Coverage {
    pub(super) fn observe(&mut self, entry: &Pending) {
        self.drained += 1;
        if entry.evidence.is_some() {
            self.findings += 1;
        }
        if let Some(work) = entry.work.filter(|w| !w.ok) {
            *self.failed.entry(work.operation.subsystem()).or_default() += 1;
        }
    }

    pub(super) fn summary(&self, rt: &Runtime, storage: &Storage) -> Value {
        json!({
            "coverage":"partial", "instrumentation":2,
            "source_state":env!("NHEVIO_BUILD_SOURCE_STATE"),
            "admission":rt.admission.snapshot(), "storage":storage,
            "queue_drained":self.drained, "evidence_drained":self.findings,
            "failed_spans_by_subsystem":self.failed,
            "performance_anomalies":self.anomalies,
            "shutdown_wait_expired_at_snapshot":rt.timed_out.load(Relaxed),
            "terminal":rt.terminal.get(),
            "missing":["uninstrumented_operations","delivery_after_snapshot","durable_sync"]
        })
    }
}

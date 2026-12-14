//! Producer data is restricted to numeric aggregates and closed enums.
//! The writer alone allocates JSON. Identifiers are local to this run.
use super::{queue_entry, Event, Relaxed, NEXT_ID};
use crate::chat::roster::{Coverage, Fetch, MemberSummary};
use serde::Serialize;

/// Monotone IDs are also used for ordering concurrent roster publications.
pub(crate) fn operation_id() -> u64 {
    NEXT_ID.fetch_add(1, Relaxed)
}

/// Classify evidence without treating missing or partial data as a violation.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Finding {
    Consistent,
    Unknown,
    Partial,
    Failed,
    Stale,
    CountMismatch,
    LoadedExceedsTotal,
    Conflict,
    Cancelled,
    Ambiguous,
    OutOfOrder,
    Incomplete,
    Reused,
    Rejected,
}

/// Independent observations at request completion, before and after publication.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct RosterCheck {
    pub reported: Option<u64>,
    pub returned: Option<u64>,
    pub prior: Option<u64>,
    #[serde(flatten)]
    pub view: MemberSummary,
}

impl RosterCheck {
    /// Only compare a list with the total from the same response.
    pub fn finding(self) -> Finding {
        let v = self.view;
        if v.fetch == Fetch::Stale {
            return Finding::Stale;
        }
        let expected = self.reported.or(self.prior);
        if v.displayed != expected || v.total != expected {
            return Finding::CountMismatch;
        }
        if v.fetch == Fetch::Failed {
            return Finding::Failed;
        }
        if self
            .reported
            .zip(self.returned)
            .is_some_and(|(n, loaded)| loaded > n)
        {
            return Finding::LoadedExceedsTotal;
        }
        if self.reported.is_none() {
            return Finding::Unknown;
        }
        if v.coverage != Coverage::Complete || v.fetch != Fetch::Success {
            return Finding::Partial;
        }
        Finding::Consistent
    }

    /// Emit one observation for a completed request, never during painting.
    pub fn record(self, ticket: crate::chat::roster::Ticket) {
        self.record_with_input(ticket, None);
    }

    pub fn record_with_input(
        self,
        ticket: crate::chat::roster::Ticket,
        input: Option<crate::chat::roster::RosterInput>,
    ) {
        queue_entry(
            Event::GroupRoster,
            None,
            Some(Evidence::Roster {
                id: ticket.operation,
                finding: self.finding(),
                input,
                value: self,
            }),
        );
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(untagged)]
pub(crate) enum Evidence {
    Check {
        id: u64,
        finding: Finding,
        #[serde(flatten)]
        observation: Check,
    },
    Unavailable {
        id: u64,
        finding: Finding,
    },
    Roster {
        id: u64,
        finding: Finding,
        #[serde(flatten)]
        value: RosterCheck,
        #[serde(skip_serializing_if = "Option::is_none")]
        input: Option<crate::chat::roster::RosterInput>,
    },
}

pub(crate) fn stale_roster(id: u64) {
    queue_entry(
        Event::GroupRoster,
        None,
        Some(Evidence::Unavailable {
            id,
            finding: Finding::Stale,
        }),
    );
}

pub(crate) fn roster_unavailable(id: u64) {
    queue_entry(
        Event::GroupRoster,
        None,
        Some(Evidence::Unavailable {
            id,
            finding: Finding::Failed,
        }),
    );
}

/// Each variant is a distinct source boundary. Neither strings nor wire IDs
/// can enter the evidence through this API.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "check", rename_all = "snake_case")]
pub enum Check {
    BatchKind,
    HydrationKind,
    BatchOwner,
    MobileWrite {
        attempted: usize,
        inserted: Option<usize>,
    },
    SnapshotWrite,
    SnapshotPersist {
        inserted: Option<usize>,
    },
    SnapshotHydrate,
    InboxOrder,
    ServerIdentity,
    SendResult,
    LocalHistoryCallback { exact: bool },
    TranslationDispatch,
    TranslationCallback,
    SeenReceipt,
    PopupOwner,
    PopupDispatch,
    PopupTarget,
    AuthorizationCallback,
    SyncCallback,
    SyncCoverage {
        persisted: Option<usize>,
        loaded: usize,
    },
    SyncResult {
        added: Option<usize>,
        imported: Option<usize>,
    },
    V2Completion {
        pending: usize,
        in_flight: bool,
        missing_metadata: bool,
    },
}

impl Check {
    pub(crate) fn emit(self, finding: Finding, operation: Option<u64>) {
        if !super::enabled() {
            return;
        }
        queue_entry(
            Event::FunctionalCheck,
            None,
            Some(Evidence::Check {
                id: operation.unwrap_or_else(operation_id),
                finding,
                observation: self,
            }),
        );
    }

    /// Different snapshots need not contain the same set of conversations.
    pub fn coverage(persisted: Option<usize>, loaded: usize) -> Finding {
        match persisted {
            Some(n) if loaded < n => Finding::Partial,
            Some(n) if loaded == n => Finding::Consistent,
            _ => Finding::Unknown,
        }
    }

    /// Ordinary updates and repeated imports are not duplicate insertions.
    pub fn batch(attempted: usize, inserted: Option<usize>) -> Finding {
        match inserted {
            None => Finding::Failed,
            Some(n) if n > attempted => Finding::CountMismatch,
            Some(n) if n < attempted => Finding::Reused,
            Some(_) => Finding::Consistent,
        }
    }

    /// Validate two adjacent cached keys without revisiting message history.
    pub fn inbox_pair(
        left: (bool, std::cmp::Reverse<i64>, bool),
        right: (bool, std::cmp::Reverse<i64>, bool),
    ) -> bool {
        match (left.0, right.0) {
            (false, true) => true,
            (true, false) => false,
            _ => left.1 < right.1 || (left.1 == right.1 && (!left.2 || right.2)),
        }
    }
}

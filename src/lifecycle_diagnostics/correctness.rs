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
        queue_entry(
            Event::GroupRoster,
            None,
            Some(Evidence::Roster {
                id: ticket.operation,
                finding: self.finding(),
                value: self,
            }),
        );
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(untagged)]
pub(crate) enum Evidence {
    Unavailable {
        id: u64,
        finding: Finding,
    },
    Roster {
        id: u64,
        finding: Finding,
        #[serde(flatten)]
        value: RosterCheck,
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

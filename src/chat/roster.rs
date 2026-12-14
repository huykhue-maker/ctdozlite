//! Group totals are server metadata. A list or a profile sample is never a total.
use super::{pick_str, SidebarMember, SidebarPresentation, Thread};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// How much of the membership list the current snapshot proves.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    #[default]
    Unknown,
    Partial,
    Complete,
    Conflicting,
}

/// Transient state, separate from durable roster coverage.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fetch {
    #[default]
    Idle,
    Loading,
    Partial,
    Failed,
    Success,
    Stale,
}

/// Numeric projection used by both group surfaces. Unknown counts stay absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MemberSummary {
    pub total: Option<u64>,
    pub loaded: u64,
    pub displayed: Option<u64>,
    pub coverage: Coverage,
    pub fetch: Fetch,
}

impl MemberSummary {
    /// Compose the shared count label. A loaded subset is explicitly qualified.
    pub fn label(self) -> String {
        let mut text = match self.displayed {
            Some(n) => format!("{n} thành viên"),
            None if self.loaded > 0 => format!("Đã tải {} · chưa rõ tổng", self.loaded),
            None => "Chưa rõ số thành viên".to_owned(),
        };
        if self.displayed.is_some() && self.coverage != Coverage::Complete {
            text.push_str(&format!(" · đã tải {}", self.loaded));
        }
        match self.fetch {
            Fetch::Loading => text.push_str(" · đang tải"),
            Fetch::Failed => text.push_str(" · tải lỗi"),
            Fetch::Partial if self.coverage == Coverage::Complete => {
                text.push_str(" · thiếu hồ sơ")
            }
            _ => {}
        }
        if self.coverage == Coverage::Conflicting
            || (self.coverage == Coverage::Partial && self.total == Some(self.loaded))
        {
            text.push_str(" · cần cập nhật");
        }
        text
    }
}

/// Counts before normalization, scoped to a single response. No profile data.
#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct RosterInput {
    pub list_entries: Option<usize>,
    pub map_entries: Option<usize>,
    pub sample_entries: Option<usize>,
    pub used_map_fallback: bool,
}

/// Response data from getmg-v2 and optional profile enrichment.
#[derive(Debug, Default)]
pub struct GroupRoster {
    pub total: Option<u64>,
    pub members: Vec<SidebarMember>,
    pub listed: bool,
    pub profiles_missing: bool,
    pub input: RosterInput,
}

fn id(raw: &str) -> Option<&str> {
    let value = raw.trim();
    (!value.is_empty() && value != "0" && value != "-1").then_some(value)
}

impl GroupRoster {
    /// Read the observed fields only. A missing group cannot clear a cached list.
    pub fn parse(info: &Value) -> Option<Self> {
        let total = info
            .get("totalMember")
            .and_then(|v| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()));
        let mut ids = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |raw: &str, seen: &mut HashSet<String>| -> bool {
            if let Some(uid) = id(raw) {
                if seen.insert(uid.to_owned()) {
                    ids.push(uid.to_owned());
                    return true;
                }
            }
            false
        };
        let list = match info.get("memVerList") {
            Some(value) => Some(value.as_array()?),
            None => None,
        };
        let map = info.get("memberVerMap").and_then(Value::as_object);
        let sample = info.get("topMember").and_then(Value::as_array);
        let input = RosterInput {
            list_entries: list.map(Vec::len),
            map_entries: map.map(serde_json::Map::len),
            sample_entries: sample.map(Vec::len),
            used_map_fallback: false,
        };
        let mut valid = true;
        if let Some(list) = list {
            for v in list {
                if let Some(uid) = v.as_str().and_then(|s| s.split('_').next()).and_then(id) {
                    add(uid, &mut seen);
                } else {
                    valid = false;
                }
            }
            if let Some(map) = map {
                // A shorter list may reflect visibility. Never expand it to match a total.
                valid &= seen.len() == map.len() && seen.iter().all(|uid| map.contains_key(uid));
            }
        } else if let Some(map) = map {
            for uid in map.keys() {
                if id(uid).is_none() {
                    valid = false;
                }
                add(uid, &mut seen);
            }
        }
        let mut top = HashMap::new();
        for p in sample.into_iter().flatten() {
            if let Some(key) = pick_str(p, &["id", "userId", "uid"]) {
                if let Some(uid) = id(&key) {
                    if !seen.contains(uid) {
                        valid = false;
                        if list.is_some() || map.is_some() {
                            continue;
                        }
                        add(uid, &mut seen);
                    }
                    top.insert(uid.to_owned(), p);
                }
            }
        }
        if ids.is_empty() && total.is_none() && list.is_none() {
            return None;
        }
        let creator = pick_str(info, &["creatorId"]);
        let admins: HashSet<_> = info
            .get("adminIds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| {
                v.as_str()
                    .map(|s| s.trim().to_owned())
                    .or_else(|| v.as_u64().map(|n| n.to_string()))
            })
            .collect();
        let mut members: Vec<_> = ids
            .into_iter()
            .map(|uid| {
                let role = if creator.as_deref().map(str::trim) == Some(&uid) {
                    "creator"
                } else if admins.contains(&uid) {
                    "admin"
                } else {
                    "member"
                };
                let mut member = SidebarMember {
                    id: uid,
                    role: role.into(),
                    ..Default::default()
                };
                if let Some(p) = top.get(&member.id) {
                    member.enrich(p);
                }
                member
            })
            .collect();
        members.sort_by_key(|m| match m.role.as_str() {
            "creator" => 0,
            "admin" => 1,
            _ => 2,
        });
        Some(Self {
            total,
            members,
            listed: valid && (list.is_some() || map.is_some()),
            profiles_missing: false,
            input,
        })
    }

    /// Resolve the same group ID spellings accepted by the request builder.
    pub fn from_map(map: &serde_json::Map<String, Value>, group: &str) -> Option<Self> {
        let clean = group
            .trim_start_matches("group_")
            .trim_start_matches(['g', 'G'])
            .trim();
        let info = map
            .get(group)
            .or_else(|| map.get(clean))
            .or_else(|| map.get(&format!("g{clean}")))?;
        Self::parse(info)
    }
}

impl SidebarMember {
    pub(crate) fn enrich(&mut self, p: &Value) {
        if let Some(n) = pick_str(p, &["displayName", "zaloName", "name"]) {
            self.name = n;
        }
        if let Some(a) = pick_str(p, &["avatar", "avt"]).filter(|a| !a.ends_with("/default")) {
            self.avatar = Some(a);
        }
    }
}

impl SidebarPresentation {
    /// A reported count alone cannot establish a visible member list.
    pub(super) fn has_member_view(&self) -> bool {
        self.roster_empty_view || !self.members.is_empty()
    }

    /// O(1) projection. Member IDs are normalized on input, never during painting.
    pub fn member_summary(&self, fetch: Fetch) -> MemberSummary {
        let loaded = self.members.len() as u64;
        let total = self.member_count;
        let coverage = match total {
            None => Coverage::Unknown,
            Some(n) if loaded > n => Coverage::Conflicting,
            Some(n) if loaded == n && self.roster_complete => Coverage::Complete,
            _ => Coverage::Partial,
        };
        MemberSummary {
            total,
            loaded,
            displayed: total,
            coverage,
            fetch,
        }
    }
}

impl Thread {
    /// Apply one successful response; failure is handled before this mutation.
    pub fn apply_roster(&mut self, mut data: GroupRoster) -> Fetch {
        if !self.is_group {
            return Fetch::Failed;
        }
        let p = &mut self.presentation;
        p.roster_revision = crate::lifecycle_diagnostics::operation_id();
        if let Some(n) = data.total {
            p.member_count = Some(n);
            p.total_verified = true;
            if let Some(tail) = self
                .avatar
                .as_deref()
                .and_then(|s| s.strip_prefix("multi:"))
                .and_then(|s| s.split_once(';'))
                .map(|(_, tail)| tail)
            {
                self.avatar = Some(format!("multi:{n};{tail}"));
            }
        }
        let empty = data.members.is_empty();
        // An explicit visible list supersedes cached suggestions, even when no ID
        // survives normalization or another field contradicts it. Missing is distinct.
        if !empty || data.input.list_entries.is_some() || (data.total == Some(0) && data.listed) {
            p.roster_empty_view = empty;
            let old: HashMap<_, _> = p.members.iter().map(|m| (&m.id, m)).collect();
            let mut retained = 0;
            for member in &mut data.members {
                if let Some(prev) = old.get(&member.id) {
                    retained += 1;
                    if member.name.is_empty() {
                        member.name.clone_from(&prev.name);
                    }
                    if member.avatar.is_none() {
                        member.avatar.clone_from(&prev.avatar);
                    }
                }
            }
            // Composite slots have no member IDs. If an old ID left the visible
            // set, discard the whole composite instead of guessing which slot it was.
            if (old.is_empty() || retained != old.len())
                && self
                    .avatar
                    .as_deref()
                    .is_some_and(|a| a.trim().starts_with("multi:"))
            {
                self.avatar = None;
            }
            p.members = data.members;
        }
        p.roster_complete = data.listed
            && data.total == Some(p.members.len() as u64)
            && (!empty || data.total == Some(0));
        if self.is_roster_only_group() {
            self.preview = self
                .presentation
                .member_count
                .map(|n| format!("Nhóm · {n} thành viên"))
                .unwrap_or_default();
        }
        if self.presentation.roster_complete && !data.profiles_missing {
            Fetch::Success
        } else {
            Fetch::Partial
        }
    }

    /// Older snapshots could have stored the page length as a total.
    pub(crate) fn restore_roster(&mut self) {
        if !self.is_group {
            return;
        }
        let p = &mut self.presentation;
        if !p.total_verified && p.member_count == Some(p.members.len() as u64) {
            p.member_count = None;
        }
        if p.roster_empty_view {
            p.members.clear();
            if self
                .avatar
                .as_deref()
                .is_some_and(|a| a.trim().starts_with("multi:"))
            {
                self.avatar = None;
            }
        }
        let mut seen = HashSet::new();
        p.members.retain_mut(|m| {
            let Some(key) = id(&m.id) else { return false };
            m.id = key.to_owned();
            seen.insert(m.id.clone())
        });
        p.roster_complete &= p.total_verified && p.member_count == Some(p.members.len() as u64);
        if self.is_roster_only_group() {
            self.preview = self
                .presentation
                .member_count
                .map(|n| format!("Nhóm · {n} thành viên"))
                .unwrap_or_default();
        }
    }
}

/// Owner token shared by the command, worker and GUI completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    pub epoch: u64,
    pub(crate) operation: u64,
}

/// Only the latest request in this account may publish a roster.
#[derive(Default)]
pub struct Requests {
    entries: HashMap<String, (Ticket, Fetch)>,
}

impl Requests {
    /// Start one automatic load or an explicit refresh.
    pub fn begin(&mut self, group: &str, epoch: u64, refresh: bool) -> Option<Ticket> {
        if self
            .entries
            .get(group)
            .is_some_and(|(t, _)| t.epoch == epoch && !refresh)
        {
            return None;
        }
        let ticket = Ticket {
            epoch,
            operation: crate::lifecycle_diagnostics::operation_id(),
        };
        self.entries
            .insert(group.to_owned(), (ticket, Fetch::Loading));
        Some(ticket)
    }

    /// Check ownership before touching any cached member or avatar.
    pub fn owns(&self, group: &str, ticket: Ticket, epoch: u64) -> bool {
        ticket.epoch == epoch && self.entries.get(group) == Some(&(ticket, Fetch::Loading))
    }

    /// Resolve exactly once; stale and duplicate completions are inert.
    pub fn finish(&mut self, group: &str, ticket: Ticket, epoch: u64, state: Fetch) -> bool {
        let Some((active, phase)) = self.entries.get_mut(group) else {
            return false;
        };
        if ticket.epoch != epoch || ticket != *active || *phase != Fetch::Loading {
            return false;
        }
        *phase = state;
        true
    }

    /// Return the visible phase without retaining a previous account.
    pub fn phase(&self, group: &str) -> Fetch {
        self.entries.get(group).map_or(Fetch::Idle, |v| v.1)
    }

    pub(crate) fn compact(
        &mut self,
        map: &HashMap<String, Vec<SidebarMember>>,
        active: Option<&String>,
    ) {
        self.entries.retain(|id, (_, state)| {
            *state == Fetch::Loading || map.contains_key(id) || Some(id) == active
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_avatar_fallback_keeps_count_only_groups_but_respects_an_empty_view() {
        let mut group = Thread {
            is_group: true,
            name: "An, Binh".into(),
            ..Default::default()
        };
        group.apply_group_sidebar_metadata(&serde_json::json!({"totalMember":2}));
        let mut restricted = group.clone();
        restricted.apply_group_sidebar_metadata(&serde_json::json!({"memVerList":[]}));
        let mut threads = [
            group,
            restricted,
            Thread {
                name: "An".into(),
                avatar: Some("https://example.invalid/a".into()),
                ..Default::default()
            },
        ];
        super::super::fill_local_group_avatars(&mut threads);
        assert!(threads[0]
            .avatar
            .as_deref()
            .is_some_and(|s| s.starts_with("multi:")));
        assert!(threads[1].avatar.is_none());
    }
}

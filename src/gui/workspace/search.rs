//! Join the bounded conversation search page by storage identity.
use super::{MessageHit, MsgHits, Thread, ZaloGuiApp};
use crate::gui::{JumpReference, QuoteJump};
use crate::store::StoredMessage;
use std::collections::HashMap;

pub(super) const LIMIT: usize = 25;

fn expired(thread: &Thread, ts: i64, now_ms: i64) -> bool {
    crate::chat::vanish_of(thread)
        .is_some_and(|setting| setting.is_expired(crate::clock::normalize_ts_ms(ts), now_ms))
}

pub(super) fn searchable(thread: &Thread, msg: &crate::chat::ChatMessage, now_ms: i64) -> bool {
    msg.allows_rich_preview() && !expired(thread, msg.ts, now_ms)
}

pub(super) fn append_stored(
    hits: &mut MsgHits,
    loaded: &[(&str, &str)],
    threads: &[Thread],
    rows: Vec<(StoredMessage, Option<bool>)>,
    now_ms: i64,
    locked: impl Fn(&Thread) -> bool,
) {
    if hits.len() >= LIMIT || rows.is_empty() {
        return;
    }

    // Only index the bounded SQL page. A RAM hit is already in the list; a
    // RAM non-hit may be a newer edit or tombstone that suppressed the match.
    let mut page = HashMap::<&str, HashMap<&str, usize>>::new();
    for (i, (row, _)) in rows.iter().take(LIMIT).enumerate() {
        if crate::chat::is_location_tombstone_text(&row.text)
            || (row.is_outgoing
                && (matches!(row.msg_type.as_str(), "chat.undo" | "undo")
                    || row.text.trim_start().starts_with("[Đã thu hồi]")))
            || row.raw_json.trim() == crate::store::VANISH_TOMBSTONE_JSON
            || loaded.contains(&(row.thread_id.as_str(), row.msg_id.as_str()))
        {
            continue;
        }
        page.entry(&row.thread_id)
            .or_default()
            .insert(&row.msg_id, i);
    }
    // Navigation addresses a thread by ID alone. Never attribute a body
    // to the first match if multiple live conversations claim that ID.
    let mut unique = HashMap::new();
    for thread in threads {
        if page.contains_key(thread.id.as_str()) {
            unique
                .entry(thread.id.as_str())
                .and_modify(|owner| *owner = None)
                .or_insert(Some(thread));
        }
    }
    let mut owners = [None; LIMIT];
    for thread in unique.into_values().flatten() {
        let Some(mut candidates) = page.remove(thread.id.as_str()) else {
            continue;
        };
        if locked(thread) {
            continue;
        }
        // Check each relevant thread once, not once per hit. SQL-only
        // operators (e.g. from:) remain valid for unchanged loaded text.
        for msg in &thread.messages {
            let key = msg.storage_message_id();
            if let Some(&index) = candidates.get(key) {
                if msg.text != rows[index].0.text
                    || msg.is_outgoing != rows[index].0.is_outgoing
                    || !searchable(thread, msg, now_ms)
                {
                    candidates.remove(key);
                }
            }
        }
        for index in candidates.into_values() {
            if rows[index].1 == Some(thread.is_group) && !expired(thread, rows[index].0.ts, now_ms)
            {
                owners[index] = Some(thread);
            }
        }
    }
    for ((row, _), owner) in rows.into_iter().zip(owners) {
        if hits.len() >= LIMIT {
            break;
        }
        if let Some(thread) = owner {
            hits.push(MessageHit {
                thread_id: row.thread_id,
                storage_id: row.msg_id,
                avatar: thread.avatar.clone(),
                title: thread.name.clone(),
                text: row.text,
                time: crate::clock::message_time(row.ts),
                group: thread.is_group,
            });
        }
    }
}

/// A single painted row can represent several photo messages.
pub(super) fn row_contains_target(indices: &[usize], target: Option<usize>) -> bool {
    target.is_some_and(|index| indices.contains(&index))
}

impl ZaloGuiApp {
    pub(in crate::gui) fn open_message_hit(&mut self, tid: &str, key: String) {
        let Some(index) = self.threads.iter().position(|t| t.id == tid) else {
            self.show_toast("Không tìm thấy hội thoại.");
            return;
        };
        let t = &self.threads[index];
        if self.is_thread_hidden_locked(&t.id, t.presentation.hidden) {
            return;
        }
        if key.trim().is_empty() || key.bytes().all(|b| b == b'0') {
            self.show_toast("Tin này chưa có mã để định vị.");
            return;
        }
        let loaded = t.messages.iter().any(|m| m.storage_message_id() == key);
        self.switch_thread_with_draft(index);
        self.quote_jump = None;
        self.filter_starred_only = false;
        self.in_chat_search_open = false;
        self.in_chat_search_focus_pending = false;
        self.in_chat_search_query.clear();
        // A new selection supersedes an older asynchronous jump even in the same chat.
        if self
            .local_history_request
            .as_ref()
            .is_some_and(|r| r.message.is_some())
        {
            self.local_history_request = None;
        }
        if loaded {
            self.focus_stored_message(key, false);
        } else if !self.request_local_history(Some(key)) {
            self.show_toast("Không thể tải tin đã lưu trên máy.");
        }
    }

    pub(in crate::gui) fn focus_stored_message(&mut self, key: String, outside: bool) {
        let Some(t) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        let jump = QuoteJump {
            thread_id: t.id.clone(),
            reference: JumpReference::Stored {
                id: key,
                epoch: crate::account_manager::account_epoch(),
            },
            highlight_until: std::time::Instant::now() + std::time::Duration::from_secs(5),
            scroll_pending: true,
        };
        if jump.target_index(&t.id, &t.messages).is_some() {
            self.quote_jump = Some(jump);
            if outside {
                self.show_toast("Tin nằm ngoài trang hiện tại. Chưa tải hết các tin ở giữa.");
            }
        } else {
            self.show_toast("Không còn tìm thấy một tin duy nhất với mã đã chọn.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ChatMessage;

    fn row(thread: &str, id: &str) -> StoredMessage {
        let mut item = StoredMessage::from(&ChatMessage {
            id: id.into(),
            text: "Trùng nội dung".into(),
            ts: 1700000000123,
            ..Default::default()
        });
        item.thread_id = thread.into();
        item
    }

    #[test]
    fn search_suppresses_only_the_same_message_in_the_same_thread() {
        let threads = ["a", "b", "locked"].map(|id| Thread {
            id: id.into(),
            ..Default::default()
        });
        let mut hits = vec![MessageHit {
            thread_id: "a".into(),
            storage_id: "1".into(),
            avatar: None,
            title: String::new(),
            text: "Trùng nội dung".into(),
            time: String::new(),
            group: false,
        }];
        append_stored(
            &mut hits,
            &[("a", "1")],
            &threads,
            vec![
                row("a", "1"),
                row("b", "2"),
                row("a", "3"),
                row("locked", "4"),
                row("missing", "5"),
            ]
            .into_iter()
            .map(|item| (item, Some(false)))
            .collect(),
            0,
            |t| t.id == "locked",
        );
        assert_eq!(
            hits.iter()
                .map(|h| (h.thread_id.as_str(), h.storage_id.as_str()))
                .collect::<Vec<_>>(),
            [("a", "1"), ("b", "2"), ("a", "3")]
        );
        append_stored(
            &mut hits,
            &[],
            &threads,
            (10..60)
                .map(|i| (row("a", &i.to_string()), Some(false)))
                .collect(),
            0,
            |_| false,
        );
        assert_eq!(hits.len(), LIMIT);
    }

    #[test]
    fn stale_sql_cannot_restore_hit_text_after_hide_or_edit_in_ram() {
        use crate::store::{parse_search_query, MessageStore};

        let mut store = MessageStore::open(":memory:").unwrap();
        let mut thread = Thread {
            id: "a".into(),
            ..Default::default()
        };
        let current = [
            ("recall", "[Tin nhắn đã thu hồi]"),
            ("delete", "[Tin nhắn đã bị xóa]"),
            ("auto-delete", "[Tin nhắn đã tự xóa]"),
            ("expired", crate::chat::VANISH_EXPIRED_TEXT),
            ("backup:edit", "Bản sửa mới"),
        ];
        for (id, text) in current {
            let mut prior = row("a", id);
            prior.is_outgoing = id == "recall";
            assert_eq!(
                store.persist_mobile_batch(&thread, [&prior], None).unwrap(),
                1
            );
            let backup = id.starts_with("backup:");
            thread.messages.push(ChatMessage {
                id: if backup { "protocol" } else { id }.into(),
                backup_local_id: backup.then(|| id.to_string()),
                is_outgoing: id == "recall",
                text: text.into(),
                ..Default::default()
            });
        }
        assert!(store.upsert_message(&row("a", "outside")).unwrap());
        let rows = store
            .search_messages_with_owner(&parse_search_query("nội dung"), LIMIT)
            .unwrap();
        assert_eq!(rows.len(), current.len() + 1);
        let mut hits = Vec::new();
        // None of the current messages still match, so the RAM hit list is empty.
        append_stored(&mut hits, &[], &[thread], rows, 0, |_| false);
        assert_eq!(
            hits.iter()
                .map(|h| h.storage_id.as_str())
                .collect::<Vec<_>>(),
            ["outside"]
        );
    }

    #[test]
    fn operator_hit_keeps_matching_loaded_text_and_respects_thread_identity() {
        use crate::store::{parse_search_query, MessageStore};

        let mut store = MessageStore::open(":memory:").unwrap();
        for (thread, id) in [("b", "1"), ("a", "2")] {
            let mut stored = row(thread, id);
            stored.sender_name = "Fixture".into();
            let owner = Thread {
                id: thread.into(),
                ..Default::default()
            };
            assert_eq!(
                store.persist_mobile_batch(&owner, [&stored], None).unwrap(),
                1
            );
        }
        let mut threads = ["a", "b"].map(|id| Thread {
            id: id.into(),
            messages: vec![ChatMessage {
                id: "1".into(),
                text: if id == "a" {
                    "[Tin nhắn đã bị xóa]"
                } else {
                    "Trùng nội dung"
                }
                .into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        threads[0].messages.push(ChatMessage {
            id: "2".into(),
            text: "[Tin nhắn đã bị xóa]".into(),
            ..Default::default()
        });
        let rows = store
            .search_messages_with_owner(&parse_search_query("from:Fixture"), LIMIT)
            .unwrap();
        assert_eq!(rows.len(), 2);
        let mut hits = Vec::new();
        append_stored(&mut hits, &[], &threads, rows, 0, |_| false);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].thread_id, "b");
    }

    #[test]
    fn hidden_text_is_not_searchable_in_ram_or_on_the_sql_page() {
        let mut rows = Vec::new();
        for (i, text) in [
            "[Tin nhắn đã thu hồi]",
            "[Tin nhắn đã bị xóa]",
            "[Tin nhắn đã tự xóa]",
            crate::chat::VANISH_EXPIRED_TEXT,
            "  [Đã thu hồi] stale",
        ]
        .into_iter()
        .enumerate()
        {
            let msg = ChatMessage {
                text: text.into(),
                is_outgoing: true,
                ..Default::default()
            };
            assert!(!searchable(&Thread::default(), &msg, 0));
            let mut item = row("a", &i.to_string());
            item.text = text.into();
            item.is_outgoing = true;
            rows.push((item, Some(false)));
        }
        let ordinary = ChatMessage {
            text: "[Tin nhắn đã bị xóa] là một ví dụ".into(),
            is_outgoing: true,
            ..Default::default()
        };
        assert!(searchable(&Thread::default(), &ordinary, 0));
        let mut legacy = row("a", "legacy");
        legacy.is_outgoing = true;
        legacy.msg_type = "chat.undo".into();
        rows.push((legacy, Some(false)));
        let mut expired = row("a", "expired");
        expired.raw_json = crate::store::VANISH_TOMBSTONE_JSON.into();
        rows.push((expired, Some(false)));
        let mut hits = Vec::new();
        let thread = Thread {
            id: "a".into(),
            ..Default::default()
        };
        append_stored(&mut hits, &[], &[thread], rows, 0, |_| false);
        assert!(hits.is_empty());
    }

    #[test]
    fn unswept_expiry_rejects_both_loaded_and_off_page_search_hits() {
        let mut thread = Thread {
            id: "a".into(),
            messages: vec![ChatMessage {
                id: "resident".into(),
                text: "Trùng nội dung".into(),
                ts: 1_700_000_000,
                ..Default::default()
            }],
            ..Default::default()
        };
        crate::chat::set_thread_vanish(&mut thread, 10, 1_700_000_000);
        let mut rows = Vec::new();
        for (id, ts) in [
            ("expired", 1_700_000_000),
            ("resident", 1_700_000_010_000),
            ("still-visible", 1_700_000_000_001),
            ("before-setting", 1_699_999_999),
        ] {
            let mut item = row("a", id);
            item.ts = ts;
            rows.push((item, Some(false)));
        }
        let mut hits = Vec::new();
        let now_ms = 1_700_000_010_000;
        assert!(searchable(&thread, &thread.messages[0], now_ms - 1));
        assert!(!searchable(&thread, &thread.messages[0], now_ms));
        append_stored(&mut hits, &[], &[thread], rows, now_ms, |_| false);
        assert_eq!(
            hits.iter()
                .map(|h| h.storage_id.as_str())
                .collect::<Vec<_>>(),
            ["still-visible", "before-setting"]
        );
    }

    #[test]
    fn search_only_previews_verified_thread_kind_for_a_shared_id() {
        use crate::store::{parse_search_query, MessageStore};

        for group in [true, false] {
            let mut db = MessageStore::open(":memory:").unwrap();
            let mut thread = Thread {
                id: "shared".into(),
                is_group: group,
                ..Default::default()
            };
            let stored = row("shared", "private-msg");
            db.persist_mobile_batch(&thread, [&stored], None).unwrap();
            let query = parse_search_query("in:shared nội dung");
            let search = |owner: &Thread| {
                let rows = db.search_messages_with_owner(&query, LIMIT).unwrap();
                let mut hits = Vec::new();
                append_stored(&mut hits, &[], std::slice::from_ref(owner), rows, 0, |_| {
                    false
                });
                hits
            };
            assert_eq!(search(&thread).len(), 1);
            let mut hits = Vec::new();
            append_stored(
                &mut hits,
                &[],
                &[thread.clone(), thread.clone()],
                db.search_messages_with_owner(&query, LIMIT).unwrap(),
                0,
                |_| false,
            );
            assert!(hits.is_empty(), "ambiguous owner displayed the stored body");
            thread.is_group = !group;
            assert!(
                search(&thread).is_empty(),
                "wrong kind displayed the stored body"
            );
            db.conn
                .execute("DELETE FROM threads WHERE thread_id='shared'", [])
                .unwrap();
            assert!(
                search(&thread).is_empty(),
                "missing kind was treated as direct or group"
            );
            assert_eq!(db.search_messages_advanced(&query, LIMIT).unwrap().len(), 1);
        }
    }

    #[test]
    fn storage_jump_keeps_identity_after_reorder_and_rejects_ambiguity() {
        let mut a = ChatMessage {
            id: "first".into(),
            text: "same".into(),
            ..Default::default()
        };
        let mut b = a.clone();
        b.id = "second".into();
        b.backup_local_id = Some("backup:second".into());
        a.client_message_id = "backup:second".into();
        let mut jump = QuoteJump {
            thread_id: "t".into(),
            reference: JumpReference::Stored {
                id: "backup:second".into(),
                epoch: crate::account_manager::account_epoch(),
            },
            highlight_until: std::time::Instant::now() + std::time::Duration::from_secs(5),
            scroll_pending: true,
        };
        let mut messages = [a, b];
        assert_eq!(jump.target_index("t", &messages), Some(1));
        messages.swap(0, 1);
        assert_eq!(jump.target_index("t", &messages), Some(0));
        assert_eq!(jump.target_index("other", &messages), None);
        assert!(row_contains_target(&[0, 1], Some(1)));
        assert!(!row_contains_target(&[0, 1], Some(2)));
        assert!(!row_contains_target(&[0, 1], None));
        messages[1] = messages[0].clone();
        assert_eq!(jump.target_index("t", &messages), None);
        for id in ["", "0", "missing"] {
            jump.reference = JumpReference::Stored {
                id: id.into(),
                epoch: crate::account_manager::account_epoch(),
            };
            assert_eq!(jump.target_index("t", &messages), None);
        }
    }
}

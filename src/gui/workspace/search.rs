//! Join the bounded conversation search page by storage identity.
use super::{MessageHit, MsgHits, Thread, ZaloGuiApp};
use crate::gui::{JumpReference, QuoteJump};
use crate::store::StoredMessage;

pub(super) const LIMIT: usize = 25;

pub(super) fn append_stored(
    hits: &mut MsgHits,
    loaded: &[(&str, &str)],
    threads: &[Thread],
    rows: Vec<StoredMessage>,
    locked: impl Fn(&Thread) -> bool,
) {
    for row in rows {
        if hits.len() >= LIMIT {
            break;
        }
        if !row.msg_id.is_empty() && loaded.contains(&(row.thread_id.as_str(), row.msg_id.as_str()))
        {
            continue;
        }
        let Some(thread) = threads.iter().find(|t| t.id == row.thread_id) else {
            continue;
        };
        if !locked(thread) {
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
            ],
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
            (10..60).map(|i| row("a", &i.to_string())).collect(),
            |_| false,
        );
        assert_eq!(hits.len(), LIMIT);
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

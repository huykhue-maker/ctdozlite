//! Join the bounded conversation search page by storage identity.
use super::{MsgHits, Thread, ZaloGuiApp};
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
        let Some((index, thread)) = threads
            .iter()
            .enumerate()
            .find(|(_, t)| t.id == row.thread_id)
        else {
            continue;
        };
        if !locked(thread) {
            hits.push((
                index,
                thread.name.clone(),
                row.text,
                crate::clock::message_time(row.ts),
                thread.is_group,
            ));
        }
    }
}

impl ZaloGuiApp {
    pub(in crate::gui) fn open_message_hit(&mut self, index: usize, query: String) {
        let Some(t) = self.threads.get(index) else {
            return;
        };
        if self.is_thread_hidden_locked(&t.id, t.presentation.hidden) {
            return;
        }
        self.switch_thread_with_draft(index);
        self.in_chat_search_open = true;
        self.in_chat_search_focus_pending = true;
        self.in_chat_search_query = query;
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
        let mut hits = vec![(
            0,
            String::new(),
            "Trùng nội dung".into(),
            String::new(),
            false,
        )];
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
        assert_eq!(hits.iter().map(|h| h.0).collect::<Vec<_>>(), [0, 1, 0]);
        append_stored(
            &mut hits,
            &[],
            &threads,
            (10..60).map(|i| row("a", &i.to_string())).collect(),
            |_| false,
        );
        assert_eq!(hits.len(), LIMIT);
    }
}

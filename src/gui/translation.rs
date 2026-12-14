//! A translation belongs to the selected local record, not any matching wire alias.
//! The worker returns the same ticket on every outcome, including no-op and failure.
use super::{ChatMessage, Session, WorkerCmd, ZaloGuiApp, WORKER_TX};
use crate::lifecycle_diagnostics::{Check, Finding};
use std::sync::Arc;

const MAX_PENDING: usize = 16;

/// Internal request payload only. Never serialize or log a ticket.
pub struct Ticket {
    account: String,
    epoch: u64,
    thread: String,
    group: bool,
    storage: String,
    original: String,
}

pub enum Outcome {
    Translated(String),
    Skipped,
    Failed,
    Stale,
}

impl Ticket {
    fn owns(&self, account: &str) -> bool {
        crate::chat::matches_account_activation(
            &self.account,
            self.epoch,
            account,
            crate::account_manager::account_epoch(),
        )
    }

    pub(super) async fn run(&self, session: &Session, source: &str, target: &str) -> Outcome {
        if !session
            .login
            .as_ref()
            .is_some_and(|login| self.owns(&login.uin))
            || !super::worker::session_matches_active(session)
        {
            return Outcome::Stale;
        }
        let target = target.trim();
        let target = if target.is_empty() { "vi" } else { target };
        let source = source.trim().to_ascii_lowercase();
        let source = if source.is_empty() || source == "auto" {
            let Some(language) = crate::chat::translate_source_for_target(&self.original, target)
            else {
                return Outcome::Skipped;
            };
            language
        } else {
            source.as_str()
        };
        if source.eq_ignore_ascii_case(target) {
            return Outcome::Skipped;
        }
        match crate::chat::translate_via_mymemory(&session.http, &self.original, source, target)
            .await
        {
            Ok(text) => Outcome::Translated(text),
            Err(_) => Outcome::Failed,
        }
    }

    fn locate(&self, app: &ZaloGuiApp) -> Result<(usize, usize), Finding> {
        if !app.is_logged_in || !self.owns(&app.user_uin) {
            return Err(Finding::Stale);
        }
        if app.app_locked {
            return Err(Finding::Rejected);
        }
        if self.thread.trim().is_empty()
            || self.storage.trim().is_empty()
            || self.storage.bytes().all(|b| b == b'0')
        {
            return Err(Finding::Unknown);
        }
        let mut candidates = app
            .threads
            .iter()
            .enumerate()
            .filter(|(_, t)| t.id == self.thread && t.is_group == self.group);
        let (i, thread) = candidates.next().ok_or(Finding::Stale)?;
        if candidates.next().is_some() {
            return Err(Finding::Ambiguous);
        }
        if app.is_thread_hidden_locked(&thread.id, thread.presentation.hidden) {
            return Err(Finding::Rejected);
        }
        let mut rows = thread
            .messages
            .iter()
            .enumerate()
            .filter(|(_, m)| m.storage_message_id() == self.storage);
        let (j, message) = rows.next().ok_or(Finding::Stale)?;
        if rows.next().is_some() {
            return Err(Finding::Ambiguous);
        }
        if !message.allows_rich_preview()
            || thread.vanish.as_ref().is_some_and(|setting| {
                setting.is_expired(
                    crate::clock::normalize_ts_ms(message.ts),
                    chrono::Utc::now().timestamp_millis(),
                )
            })
        {
            return Err(Finding::Rejected);
        }
        if message.text != self.original {
            return Err(Finding::Stale);
        }
        Ok((i, j))
    }
}

pub(super) fn pending(tickets: &[Arc<Ticket>], thread: &str, group: bool, storage: &str) -> bool {
    tickets
        .iter()
        .any(|t| t.thread == thread && t.group == group && t.storage == storage)
}

impl ZaloGuiApp {
    pub(super) fn begin_translation(
        &mut self,
        thread: &str,
        group: bool,
        message: &ChatMessage,
    ) -> Option<Arc<Ticket>> {
        if pending(
            &self.translations,
            thread,
            group,
            message.storage_message_id(),
        ) {
            self.show_toast("Đang dịch tin này…");
            return None;
        }
        if self.translations.len() >= MAX_PENDING {
            Check::TranslationDispatch.emit(Finding::Rejected, None);
            self.show_toast("Đang dịch nhiều tin. Hãy thử lại sau.");
            return None;
        }
        let ticket = Arc::new(Ticket {
            account: self.user_uin.clone(),
            epoch: crate::account_manager::account_epoch(),
            thread: thread.into(),
            group,
            storage: message.storage_message_id().into(),
            original: message.text.clone(),
        });
        if let Err(finding) = ticket.locate(self) {
            Check::TranslationDispatch.emit(finding, None);
            self.show_toast("Không thể xác định tin nhắn để dịch.");
            return None;
        }
        self.translations.push(ticket.clone());
        Some(ticket)
    }

    pub(super) fn request_translation(
        &mut self,
        thread: &str,
        group: bool,
        message: &ChatMessage,
        source: &str,
    ) {
        let Some(ticket) = self.begin_translation(thread, group, message) else {
            return;
        };
        if WORKER_TX.get().is_some_and(|tx| {
            tx.send(WorkerCmd::TranslateMessage {
                ticket: ticket.clone(),
                source_lang: source.to_owned(),
                target_lang: self.settings.translate_target.clone(),
            })
            .is_ok()
        }) {
            self.show_toast("🌐 Đang dịch…");
        } else {
            self.translations.retain(|t| !Arc::ptr_eq(t, &ticket));
            Check::TranslationDispatch.emit(Finding::Failed, None);
            self.show_toast("Không thể bắt đầu dịch.");
        }
    }

    pub(super) fn finish_translation(&mut self, ticket: Arc<Ticket>, outcome: Outcome) {
        // Pointer identity cannot be reused while any older completion holds its Arc.
        let Some(slot) = self
            .translations
            .iter()
            .position(|t| Arc::ptr_eq(t, &ticket))
        else {
            Check::TranslationCallback.emit(Finding::Stale, None);
            return;
        };
        self.translations.swap_remove(slot);
        let (i, j) = match ticket.locate(self) {
            Ok(indices) => indices,
            Err(finding) => {
                Check::TranslationCallback.emit(finding, None);
                return;
            }
        };
        match outcome {
            Outcome::Translated(text) => self.threads[i].messages[j].translation = Some(text),
            Outcome::Stale => Check::TranslationCallback.emit(Finding::Stale, None),
            Outcome::Skipped => self.show_toast("Tin đã đúng ngôn ngữ đích hoặc quá ngắn."),
            Outcome::Failed => {
                Check::TranslationCallback.emit(Finding::Failed, None);
                self.show_toast("Dịch không thành công. Hãy thử lại sau.");
            }
        }
    }
}

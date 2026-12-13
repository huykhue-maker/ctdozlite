//! Paged history sync for groups, "Cloud của tôi", and mobile message sync (`Đồng bộ tin nhắn từ điện thoại`, #19, #23, #68).
//!
//! - Group & Cloud history walks `/api/cm/getoldv2` backwards 50 messages at a time from the oldest
//!   message already in `zalo_history.db`, so a second run resumes where the first stopped.
//! - Phone message sync (`sync_phone_messages`, #68) triggers Zalo's mobile pull endpoints
//!   (`/api/message/pull_mobile_msg` cmd `12000` & `/api/transfer-sync-v2/request-sync` cmd `12888`),
//!   drains `lp_chat` multi-batch queues (`getChatFromPolling`), batch-queries `/api/preloadconvers/get-last-msgs`
//!   across all 1-1 and group threads in 25-thread chunks, and syncs recent cloud/group history into `zalo_history.db`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};

use crate::chat::{self, Thread};
use crate::lifecycle_diagnostics::{record, Event};
use crate::session::Session;
use crate::store::{self, MessageStore};

const PAGE: u32 = 50;
/// Pages per thread per run (1 000 messages); run again to go further back.
const MAX_PAGES: usize = 20;
const PAUSE: Duration = Duration::from_millis(400);

/// Set by the GUI's "Dừng" button; checked between pages.
pub static CANCEL: AtomicBool = AtomicBool::new(false);
/// True while a Cloud/Group sync runs, so a second click doesn't start a parallel one.
pub static RUNNING: AtomicBool = AtomicBool::new(false);

/// Set by the GUI's "Dừng đồng bộ điện thoại" button (#68).
pub static PHONE_SYNC_CANCEL: AtomicBool = AtomicBool::new(false);
/// True while a phone message sync (`sync_phone_messages`) is active (#68).
pub static PHONE_SYNC_RUNNING: AtomicBool = AtomicBool::new(false);
mod v1;
pub(crate) mod v2;
pub use v2::{V2Attempt, V2Phase, V2Progress};
pub use v1::{V1Control, V1Progress, V1Request};

/// Serialize snapshot updates. Background requests may be coalesced, a manual
/// request must wait for the running refresh instead of being discarded.
pub struct SyncQueue(std::sync::Arc<tokio::sync::Semaphore>);

impl Default for SyncQueue {
    fn default() -> Self {
        Self(std::sync::Arc::new(tokio::sync::Semaphore::new(1)))
    }
}

/// A reservation is taken before the worker spawns its asynchronous task.
pub enum SyncReservation {
    Ready(tokio::sync::OwnedSemaphorePermit),
    Waiting(std::sync::Arc<tokio::sync::Semaphore>),
}

impl SyncQueue {
    /// Returns no reservation for a redundant background refresh.
    pub fn reserve(&self, manual: bool) -> Option<SyncReservation> {
        match self.0.clone().try_acquire_owned() {
            Ok(permit) => Some(SyncReservation::Ready(permit)),
            Err(_) if manual => Some(SyncReservation::Waiting(self.0.clone())),
            Err(_) => None,
        }
    }
}

async fn persist_thread_snapshot(db_path: &str, snapshot: Thread) -> Result<usize> {
    let acc_db = db_path.to_string();
    tokio::task::spawn_blocking(move || {
        // A history page can finish after the user changes read-point or vanish settings.
        let n = store::persist_received_messages(
            &mut MessageStore::open(&acc_db)?,
            std::slice::from_ref(&snapshot),
        )?;
        Ok(n)
    })
    .await?
}

/// Fetch older pages for `t` until the server has nothing older, `MAX_PAGES` is hit, or the user
/// cancels. Each page is committed immediately so a crash or cancel loses nothing. SQLite work
/// runs on the blocking pool; no connection is held across an await.
/// Returns how many messages were new to the database.
pub async fn sync_thread(s: &Session, t: &mut Thread) -> Result<usize> {
    let id = t.id.clone();
    let uin = s
        .login
        .as_ref()
        .map(|l| l.uin.as_str())
        .unwrap_or_default()
        .to_string();
    let db_path = store::db_path_for_account(&uin);

    let db_for_load = db_path.clone();
    let id_for_load = id.clone();
    let mut loaded_thread = t.clone();
    let (loaded_thread, oldest_db) = tokio::task::spawn_blocking(move || {
        let oldest = MessageStore::open(&db_for_load).ok().and_then(|st| {
            let _ = st.hydrate_single_thread(&mut loaded_thread, 1000);
            st.oldest_msg_id(&id_for_load)
        });
        (loaded_thread, oldest)
    })
    .await?;
    *t = loaded_thread;

    let mut added = 0;
    let mut is_old = false;
    let mut cursor = oldest_db.unwrap_or_default();

    if t.messages.is_empty() {
        let resp = match chat::get_cloud_messages(s, &t.id, "0", false, PAGE).await {
            Ok(r) => r,
            Err(e) if chat::is_cloud_stop_retry(&e) => return Ok(0),
            Err(e) => return Err(e),
        };
        let before = t.messages.len();
        chat::merge_group_history(t, &resp);
        if t.messages.len() > before {
            added += persist_thread_snapshot(&db_path, t.clone()).await?;
        }
        let (has_more, next_is_old, resp_cursor) = chat::parse_cloud_page_meta(&resp);
        if !has_more {
            return Ok(added);
        }
        is_old = next_is_old;
        cursor = require_next_cursor(resp_cursor.or_else(|| next_cursor(t, "")), "")?;
        tokio::time::sleep(PAUSE).await;
    } else if cursor.is_empty() {
        cursor = next_cursor(t, "").unwrap_or_else(|| "0".to_string());
    }

    for _ in 0..MAX_PAGES {
        if CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let resp = match chat::get_cloud_messages(s, &t.id, &cursor, is_old, PAGE).await {
            Ok(r) => r,
            Err(e) if chat::is_cloud_stop_retry(&e) => break,
            Err(e) => return Err(e),
        };
        let (has_more, next_is_old, resp_cursor) = chat::parse_cloud_page_meta(&resp);
        let before = t.messages.len();
        chat::merge_group_history(t, &resp);
        if t.messages.len() > before {
            added += persist_thread_snapshot(&db_path, t.clone()).await?;
        }
        if t.messages.len() == before && !is_old && next_is_old && has_more {
            // Server signaled cold-storage pagination (`isOld = 1`) for this cursor; retry page once via getoldv2.
            is_old = true;
            tokio::time::sleep(PAUSE).await;
            continue;
        }
        is_old = next_is_old;
        if !has_more {
            break;
        }
        cursor = require_next_cursor(resp_cursor.or_else(|| next_cursor(t, &cursor)), &cursor)?;
        tokio::time::sleep(PAUSE).await;
    }
    Ok(added)
}

fn sync_error_summary(error: &anyhow::Error) -> String {
    if let Some(error) = error.downcast_ref::<crate::session::SessionError>() {
        format!("Zalo trả mã lỗi {}", error.code)
    } else if let Some(error) = error.downcast_ref::<reqwest::Error>() {
        if error.is_timeout() {
            "hết thời gian chờ kết nối".into()
        } else {
            "lỗi kết nối đến Zalo".into()
        }
    } else {
        "lỗi đồng bộ; xem log --dev".into()
    }
}

/// Returns `true` for numeric server message IDs accepted as `/api/cm/getoldv2` cursors.
/// Local synthetic IDs (`out_*`, `msg_*`, `{thread}_{ts}`) and `"0"` are rejected by the server.
pub fn is_server_msg_id(id: &str) -> bool {
    !id.is_empty() && id != "0" && id.bytes().all(|b| b.is_ascii_digit())
}

/// Scan `messages` (assumed sorted oldest-first) for the oldest valid numeric server message ID.
pub fn oldest_server_msg_id(messages: &[chat::ChatMessage]) -> Option<String> {
    messages
        .iter()
        .map(|m| m.id.as_str())
        .find(|id| is_server_msg_id(id))
        .map(str::to_string)
}

/// Next pagination step after merging one cloud history page (`/api/cm/getrecentv2` or `getoldv2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudPageAction {
    /// Retry the same cursor against cold storage (`isOld = 1` / `getoldv2`).
    SwitchToOldStorage,
    /// Advance to `next_cursor` and request the next older page.
    Continue {
        next_cursor: String,
        next_is_old: bool,
    },
    /// Server reported `more_after = true` but did not return a distinct valid cursor.
    /// Treated as a retryable failure so the thread is never permanently locked out.
    Stalled,
    /// Server explicitly reported `more_after = false` (no older history).
    Exhausted,
}

/// Decide the next cloud pagination step from the merged page metadata.
///
/// Unlike a naive `new_len == prev_len` check, a page containing only already-persisted or
/// filtered messages still advances when `more_after` is `true` and the cursor moves to a
/// distinct valid server message ID; the caller bounds total iterations via `MAX_CLOUD_PAGES`.
pub fn next_cloud_page_action(
    cursor: &str,
    is_old: bool,
    prev_len: usize,
    new_len: usize,
    more_after: bool,
    next_is_old: bool,
    next_cursor: Option<String>,
) -> CloudPageAction {
    if new_len == prev_len && !is_old && next_is_old && more_after {
        return CloudPageAction::SwitchToOldStorage;
    }
    if !more_after {
        return CloudPageAction::Exhausted;
    }
    match next_cursor.filter(|nc| is_server_msg_id(nc) && nc != cursor) {
        Some(nc) => CloudPageAction::Continue {
            next_cursor: nc,
            next_is_old,
        },
        None => CloudPageAction::Stalled,
    }
}

/// Compute the SQLite read window for a `LoadGroupHistory` request, respecting any prior
/// window escalation (`min_window`) when earlier clicks hit a full raw window of duplicate rows.
pub fn compute_local_db_window(have: usize, min_window: usize) -> usize {
    have.saturating_add(300).max(min_window).max(500)
}

/// Compute the escalated minimum SQLite window for the next click when a full raw window
/// (`raw_db_rows >= load_limit`) yielded no additional deduplicated messages (`loaded_len <= have`).
/// Returns `None` when the window should reset (more messages were delivered or DB is exhausted).
pub fn next_escalated_db_window(
    load_limit: usize,
    raw_db_rows: usize,
    loaded_len: usize,
    have: usize,
) -> Option<usize> {
    if raw_db_rows >= load_limit && loaded_len <= have {
        Some(load_limit.saturating_add(300))
    } else {
        None
    }
}

/// Final UI notification outcome after a `LoadGroupHistory` request finishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HistoryLoadOutcome {
    /// Delivered `added` older messages to the thread.
    LoadedMore { added: usize },
    /// Transient network or API failure; never lock out the load-more button.
    TransientError,
    /// Group/Cloud history is exhausted both locally and on the server.
    ReachedStart,
    /// User explicitly requested older 1-1 DM history and local SQLite is exhausted.
    DirectChatLocalExhausted,
    /// Silent completion (for example, auto-hydrate on a 1-1 DM with no extra local rows).
    Silent,
}

/// Decide which UI event to emit after a `LoadGroupHistory` run completes.
///
/// Local exhaustion is determined by comparing `raw_db_rows < load_limit` (raw SQLite rows
/// returned before in-memory deduplication) instead of comparing deduped `loaded_len >= COUNT(*)`,
/// which can stay false forever if any near-duplicate pair was merged in RAM.
#[allow(clippy::too_many_arguments)]
pub fn decide_history_load_outcome(
    is_cloud_backed: bool,
    user_initiated: bool,
    have: usize,
    loaded_len: usize,
    raw_db_rows: usize,
    load_limit: usize,
    server_exhausted: bool,
    has_api_error: bool,
) -> HistoryLoadOutcome {
    if loaded_len > have {
        return HistoryLoadOutcome::LoadedMore {
            added: loaded_len - have,
        };
    }
    if has_api_error {
        return HistoryLoadOutcome::TransientError;
    }
    let local_db_exhausted = raw_db_rows < load_limit;
    if is_cloud_backed && server_exhausted && local_db_exhausted {
        return HistoryLoadOutcome::ReachedStart;
    }
    if !is_cloud_backed && user_initiated && local_db_exhausted {
        return HistoryLoadOutcome::DirectChatLocalExhausted;
    }
    HistoryLoadOutcome::Silent
}

/// Returns `true` when selecting a thread should trigger a one-shot hydration from SQLite
/// (and cloud for groups / Cloud của tôi).
///
/// `already_hydrated` is tracked separately from `reached_start` so 1-1 DMs with `<= preload_limit`
/// messages are hydrated once instead of re-triggering on every conversation switch.
pub fn should_auto_hydrate_thread(
    switched_thread: bool,
    current_len: usize,
    preload_limit: usize,
    already_hydrated: bool,
    reached_start: bool,
) -> bool {
    (switched_thread || current_len == 0)
        && current_len <= preload_limit
        && !already_hydrated
        && !reached_start
}

/// The oldest server message id after a merge, or `None` when the page didn't move the cursor
/// back (the server returned only messages we already had); continuing would loop forever.
/// Local echoes (`out_*`) are not valid cursors, hence the digits-only filter.
fn next_cursor(t: &Thread, current: &str) -> Option<String> {
    oldest_server_msg_id(&t.messages).filter(|oldest| oldest != current)
}

fn require_next_cursor(candidate: Option<String>, current: &str) -> Result<String> {
    candidate
        .filter(|cursor| !cursor.is_empty() && cursor != current)
        .ok_or_else(|| {
            anyhow::anyhow!("server indicated more history but the cursor did not advance")
        })
}

static LATEST_MOBILE_TEMP_KEY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Record a fresh `temp_key` received from a `transfer_after_login` control event.
pub fn set_latest_mobile_temp_key(temp_key: &str) {
    if let Ok(mut g) = LATEST_MOBILE_TEMP_KEY.lock() {
        *g = temp_key.trim().to_string();
    }
}

/// Return the most recent `temp_key` issued by the user's phone on login (if any).
pub fn latest_mobile_temp_key() -> String {
    LATEST_MOBILE_TEMP_KEY
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}
static LAST_PHONE_SYNC_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn set_last_phone_sync_error(error: Option<String>) {
    if let Ok(mut g) = LAST_PHONE_SYNC_ERROR.lock() {
        *g = error;
    }
}

/// Why the phone (Sync V2) step of the last `sync_phone_messages` run could not start,
/// e.g. no Zalo PC WASM on this machine. `None` when it started or was not attempted.
pub fn last_phone_sync_error() -> Option<String> {
    LAST_PHONE_SYNC_ERROR.lock().ok().and_then(|g| g.clone())
}

static CURRENT_SYNC_KEYS: std::sync::Mutex<Option<(rsa::PrivateKey, String)>> =
    std::sync::Mutex::new(None);

/// Retrieve the active RSA 2048 keys used for mobile sync decryption without consuming them.
pub fn get_sync_keys() -> Option<(rsa::PrivateKey, String)> {
    CURRENT_SYNC_KEYS.lock().ok().and_then(|g| g.clone())
}

/// Retrieve the active RSA 2048 public key.
pub fn get_sync_public_key() -> Option<String> {
    CURRENT_SYNC_KEYS.lock().ok().and_then(|g| g.as_ref().map(|(_, pub_k)| pub_k.clone()))
}
/// Clear the active sync keys once sync is finalized.
pub fn clear_sync_keys() {
    if let Ok(mut g) = CURRENT_SYNC_KEYS.lock() {
        *g = None;
    }
}

/// Load (hoặc gen 1 lần + lưu `accounts/<uin>/sync_rsa_identity.json`) RSA-2048 key cố định của
/// tài khoản cho V1 `pullMobileMsg` (`cmd 12000`). Đúng Zalo PC: phone match
/// `pc_name`+`public_key` khi gửi `user_confirm` về — key mới mỗi lần khiến
/// phone thấy thiết bị lạ, bấm vào thông báo không mở được.
pub fn generate_sync_public_key_for(uin: &str) -> String {
    use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey, EncodePublicKey};
    use rsa::{PrivateKey, PublicKey};
    use base64::Engine;

    let path = crate::account_manager::sync_rsa_path_for(uin);
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(pem) = v.get("private_pem").and_then(|x| x.as_str()) {
                if let Ok(priv_key) = PrivateKey::from_pkcs8_pem(pem) {
                    let pub_key = PublicKey::from(&priv_key);
                    if let Ok(der) = pub_key.to_public_key_der() {
                        let b64 = base64::engine::general_purpose::STANDARD.encode(der.as_bytes());
                        if let Ok(mut g) = CURRENT_SYNC_KEYS.lock() {
                            *g = Some((priv_key, b64.clone()));
                        }
                        return b64;
                    }
                }
            }
        }
    }
    if let Ok(priv_key) = PrivateKey::new(&mut getrandom::SysRng, 2048) {
        let pub_key = PublicKey::from(&priv_key);
        if let Ok(der) = pub_key.to_public_key_der() {
            let b64 = base64::engine::general_purpose::STANDARD.encode(der.as_bytes());
            if let Ok(pem) = priv_key.to_pkcs8_pem(rsa::pkcs8::LineEnding::LF) {
                let doc = serde_json::json!({ "private_pem": pem.as_str() });
                let text = serde_json::to_string_pretty(&doc).unwrap_or_default();
                let _ = crate::data_dir::write_private_atomic(&path, text.as_bytes());
            }
            if let Ok(mut g) = CURRENT_SYNC_KEYS.lock() {
                *g = Some((priv_key, b64.clone()));
            }
            return b64;
        }
    }
    String::new()
}

/// Wrapper giữ tương thích chữ ký cũ, tự đọc theo `active_uin()`.
pub fn generate_sync_public_key() -> String {
    let uin = crate::account_manager::active_uin();
    generate_sync_public_key_for(&uin)
}
/// Synchronize 1-1 and group messages from the user's phone and Zalo cloud (`Đồng bộ tin nhắn từ điện thoại`, #68).
///
/// Workflow:
/// 1. Sends mobile pull signal (tries Sync V2 `cmd 590` first for iOS, and automatically falls back
///    to Sync V1 `/api/message/pull_mobile_msg` `cmd 12000` for Android if V2 receives no response).
/// 2. Drains `lp_chat` (`get_chat_from_polling`) across multiple batches to collect queued 1-1 & group messages.
/// 3. Queries `/api/preloadconvers/get-last-msgs` (`get_last_msgs`) in 25-thread batches across all
///    1-1 and group conversations and merges messages into `threads`.
/// 4. Fetches recent & older pages via `/api/cm/getrecentv2` and `/api/cm/getoldv2` for Cloud & groups.
/// 5. Persists all merged messages to per-account SQLite (`accounts/<uin>_history.db`) and cache.
///
/// Returns `(added_messages, synced_threads_count)`.
pub async fn sync_phone_messages<F>(
    s: &Session,
    poll_state: &tokio::sync::Mutex<chat::PollState>,
    threads: &mut Vec<Thread>,
    on_progress: F,
) -> Result<(usize, usize)>
where
    F: FnMut(f32, String),
{
    sync_phone_messages_opts(s, poll_state, threads, true, on_progress).await
}

/// Detailed result for the GUI so partial fetch failures are not reported as success.
#[derive(Debug, Default)]
pub(crate) struct PhoneSyncReport {
    pub(crate) added: usize,
    pub(crate) active_threads: usize,
    pub(crate) persisted_threads: usize,
    pub(crate) phone_result: Option<Result<usize, String>>,
    pub(crate) warnings: Vec<String>,
}

/// Synchronize messages with explicit control over whether to send a wake-up/pull prompt
/// (`send_phone_prompt`) to the user's phone or only drain server/cloud queues.
pub async fn sync_phone_messages_opts<F>(
    s: &Session,
    poll_state: &tokio::sync::Mutex<chat::PollState>,
    threads: &mut Vec<Thread>,
    send_phone_prompt: bool,
    on_progress: F,
) -> Result<(usize, usize)>
where
    F: FnMut(f32, String),
{
    let report =
        sync_phone_messages_with_report(s, poll_state, threads, send_phone_prompt, None, on_progress)
            .await?;
    Ok((report.added, report.active_threads))
}

/// Save received messages, then restore the visible page including phone-only conversations.
/// Only fresh SQLite inserts count as new, even with a completely cold UI cache.
///
/// # Errors
/// Propagates write and hydration errors without publishing an incomplete snapshot.
pub fn persist_sync_snapshot(store: &mut MessageStore, threads: &mut Vec<Thread>) -> Result<usize> {
    persist_snapshot(store, threads, None)
}

fn persist_snapshot(store: &mut MessageStore, threads: &mut Vec<Thread>, operation: Option<u64>) -> Result<usize> {
    use crate::lifecycle_diagnostics::{Check, Finding};
    let result = store::persist_received_messages(store, threads);
    Check::SnapshotPersist { inserted: result.as_ref().ok().copied() }.emit(
        if result.is_ok() { Finding::Consistent } else { Finding::Failed }, operation);
    let inserted = result?;
    store.hydrate_threads(threads, 100).inspect_err(|_| {
        Check::SnapshotHydrate.emit(Finding::Failed, operation);
    })?;
    Ok(inserted)
}

/// Synchronize messages and retain non-fatal endpoint failures for the completion event.
///
/// # Errors
/// Returns an error when there is no active login or required local persistence fails.
pub(crate) async fn sync_phone_messages_with_report<F>(
    s: &Session,
    poll_state: &tokio::sync::Mutex<chat::PollState>,
    threads: &mut Vec<Thread>,
    send_phone_prompt: bool,
    operation: Option<u64>,
    mut on_progress: F,
) -> Result<PhoneSyncReport>
where
    F: FnMut(f32, String),
{
    if s.login.is_none() {
        anyhow::bail!("chưa đăng nhập");
    }
    let uin = s
        .login
        .as_ref()
        .map(|l| l.uin.as_str())
        .unwrap_or_default()
        .to_string();
    let epoch = crate::account_manager::account_epoch();
    let pub_key = generate_sync_public_key_for(&uin);
    let mut warnings = Vec::new();
    let mut phone_result = None;
    let mut mobile_added = 0;

    if send_phone_prompt {
        crate::lifecycle_diagnostics::record(crate::lifecycle_diagnostics::Event::SyncRequested);
        set_last_phone_sync_error(None);

        // Probe V2 first to avoid two overlapping transfers on the phone.
        on_progress(
            0.10,
            "📲 Đang gửi yêu cầu đồng bộ tới Zalo trên điện thoại (hãy mở Zalo trên điện thoại và bấm 'Đồng bộ ngay')…".to_string(),
        );
        let partitions = chat::resolve_thread_partitions(s, threads).await;

        if epoch != crate::account_manager::account_epoch() || PHONE_SYNC_CANCEL.load(Ordering::Acquire) {
            return Ok(PhoneSyncReport::default());
        }
        let mut v1_request = None;
        if let Some(progress) = v2::run(s, &partitions, epoch, &mut on_progress).await {
            if epoch != crate::account_manager::account_epoch() || progress.phase == V2Phase::Cancelled {
                return Ok(PhoneSyncReport::default());
            }
            mobile_added = progress.inserted;
            let result = progress.result();
            if let Err(note) = &result {
                set_last_phone_sync_error(Some(note.clone()));
                on_progress(0.17, note.clone());
            } else {
                record(Event::SyncPhoneImported);
                clear_sync_keys();
                let _ = chat::clean_sync(s, &pub_key).await;
            }
            phone_result = Some(result);
        } else {
            record(Event::SyncFallback);
            if !pub_key.is_empty() {
                if PHONE_SYNC_CANCEL.load(Ordering::Acquire) || epoch != crate::account_manager::account_epoch() {
                    return Ok(PhoneSyncReport::default());
                }
                let request = V1Request::register();
                match chat::request_phone_sync(s, &pub_key).await {
                    Ok(resp) => {
                        let ec = resp
                            .get("error_code")
                            .and_then(serde_json::Value::as_i64);
                        let code = ec.map_or_else(|| "missing".to_owned(), |code| code.to_string());
                        if ec == Some(0) {
                            record(Event::SyncV1Accepted);
                            v1_request = Some(request);
                            on_progress(
                                0.15,
                                "📲 Đã gửi yêu cầu đồng bộ tới Zalo trên điện thoại — hãy mở Zalo trên điện thoại và bấm 'Đồng bộ'…".to_string(),
                            );
                        } else {
                            let err = format!("⚠️ Yêu cầu đồng bộ V1 thất bại (mã {code}).");
                            set_last_phone_sync_error(Some(err.clone()));
                            on_progress(0.15, err);
                        }
                    }
                    Err(e) => {
                        let err = crate::login::authentication_failure_message(&e, "⚠️ Không gửi được yêu cầu đồng bộ tới điện thoại.").to_owned();
                        set_last_phone_sync_error(Some(err.clone()));
                        on_progress(0.15, err);
                    }
                }
            } else {
                let err = "⚠️ Không tạo được khoá RSA đồng bộ cho điện thoại".to_string();
                set_last_phone_sync_error(Some(err.clone()));
                on_progress(0.15, err);
            }
            if v1_request.is_none() {
                record(Event::SyncV1RequestFailed);
            }
        }

        if let Some(request) = v1_request {
            let outcome = request.wait(&mut on_progress).await;
            if epoch != crate::account_manager::account_epoch() {
                return Ok(PhoneSyncReport::default());
            }
            let mut inserted = 0;
            let result = match outcome {
                V1Progress::Imported(count) => {
                    inserted = count;
                    record(Event::SyncPhoneImported);
                    Ok(count)
                }
                V1Progress::PackageFailed(note, count) => {
                    inserted = count;
                    Err(note)
                }
                V1Progress::TransferFailed(code) => Err(format!("Lỗi chuyển dữ liệu V1 (mã {code}).")),
                V1Progress::Rejected => Err("Bạn đã từ chối yêu cầu đồng bộ trên điện thoại.".into()),
                V1Progress::Waiting => Err("Hết thời gian chờ xác nhận đồng bộ trên điện thoại.".into()),
                V1Progress::PreparationTimedOut => Err(
                    "Hết thời gian chờ gói V1. Nếu điện thoại vẫn đang chuẩn bị, hãy chờ trước khi thử lại.".into()
                ),
                V1Progress::Confirmed | V1Progress::Importing => {
                    Err("Hết thời gian chờ dữ liệu đồng bộ V1 từ điện thoại.".into())
                }
                V1Progress::Cancelled => {
                    if PHONE_SYNC_CANCEL.load(Ordering::Acquire) {
                        let _ = chat::cancel_phone_sync(s, &pub_key).await;
                    }
                    return Ok(PhoneSyncReport::default());
                }
            };
            if let Err(note) = &result {
                set_last_phone_sync_error(Some(note.clone()));
                on_progress(1.0, note.clone());
                let _ = chat::cancel_phone_sync(s, &pub_key).await;
            } else {
                clear_sync_keys();
                let _ = chat::clean_sync(s, &pub_key).await;
            }
            if epoch != crate::account_manager::account_epoch() {
                return Ok(PhoneSyncReport::default());
            }
            mobile_added = inserted;
            phone_result = Some(result);
        }

        if epoch != crate::account_manager::account_epoch() {
            return Ok(PhoneSyncReport::default());
        }
        if phone_result.is_none() {
            phone_result = last_phone_sync_error().map(Err);
        }
    }
    // Phase 1b: Synchronize pinned conversations from server (/api/pinconvers/list, #87)
    on_progress(
        0.18,
        "📌 Đang đồng bộ danh sách hội thoại đã ghim từ máy chủ Zalo…".to_string(),
    );
    if let Ok(pinned_val) = chat::get_pinned(s).await {
        let pinned_ids = chat::parse_pinned_conversations(&pinned_val);
        chat::apply_pinned_threads(threads, &pinned_ids);
    }

    if send_phone_prompt && PHONE_SYNC_CANCEL.load(Ordering::Relaxed) {
        return Ok(PhoneSyncReport::default());
    }

    // Phase 2: Drain `lp_chat` only when native WebSocket is offline (matches Zalo PC,
    // which relies on WS 510/511 pull instead of web HTTP long-polling when socket is open).
    if !crate::socket::is_connected() {
        on_progress(
            0.22,
            "📥 WebSocket ngoại tuyến — nhận hàng đợi tin nhắn dự phòng qua HTTP…".to_string(),
        );
        for batch_idx in 0..5 {
            if send_phone_prompt && PHONE_SYNC_CANCEL.load(Ordering::Relaxed) {
                return Ok(PhoneSyncReport {
                    warnings,
                    ..PhoneSyncReport::default()
                });
            }
            let lp_res = {
                let mut ps = poll_state.lock().await;
                chat::get_chat_from_polling(s, &mut ps).await
            };
            let lp_resp = match lp_res {
                Ok(response) => response,
                Err(error) => {
                    warnings.push(format!("Hàng đợi tin nhắn: {}", sync_error_summary(&error)));
                    break;
                }
            };
            chat::merge_previews(threads, &lp_resp);
            if let Some(data_node) = lp_resp.get("data") {
                crate::unread::merge_read_points(threads, data_node);
            }
            let data_node = lp_resp.get("data").unwrap_or(&lp_resp);
            let more = data_node
                .get("more")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0);
            let has_reset = data_node
                .get("resetLastActionId")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|r| !r.is_empty() && r != "0");
            on_progress(
                0.22 + (batch_idx as f32 + 1.0) * 0.04,
                format!("📥 Đã nhận lô hàng đợi #{} từ điện thoại…", batch_idx + 1),
            );
            if more == 0 && !has_reset {
                break;
            }
        }
    }

    // Phase 3: Batch-query `/api/preloadconvers/get-last-msgs` across all 1-1 and group conversations
    on_progress(
        0.45,
        "🔄 Đang đồng bộ tin nhắn các cuộc trò chuyện 1-1 & nhóm…".to_string(),
    );
    match chat::get_last_msgs(s, &[]).await {
        Ok(response) => chat::merge_previews(threads, &response),
        Err(error) => warnings.push(format!(
            "Tải danh sách hội thoại: {}",
            sync_error_summary(&error)
        )),
    }
    let known_ids: Vec<String> = threads
        .iter()
        .filter(|t| !t.id.is_empty())
        .map(|t| {
            if t.is_group && !t.id.starts_with('g') && !t.id.starts_with("group_") {
                format!("g{}", t.id)
            } else {
                t.id.clone()
            }
        })
        .collect();
    let chunks: Vec<&[String]> = known_ids.chunks(25).collect();
    let total_chunks = chunks.len().max(1);
    for (idx, chunk) in chunks.into_iter().enumerate() {
        if send_phone_prompt && PHONE_SYNC_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        match chat::get_last_msgs(s, chunk).await {
            Ok(response) => chat::merge_previews(threads, &response),
            Err(error) => warnings.push(format!(
                "Tải tin nhắn xem trước lô {}: {}",
                idx + 1,
                sync_error_summary(&error)
            )),
        }
        let frac = 0.45 + 0.25 * ((idx + 1) as f32 / total_chunks as f32);
        on_progress(
            frac,
            format!(
                "🔄 Đang đồng bộ hội thoại 1-1 & nhóm ({}/{total_chunks} nhóm lô)…",
                idx + 1
            ),
        );
        tokio::time::sleep(Duration::from_millis(120)).await;
    }

    // Phase 4: Sync Cloud & group conversations via `/api/cm/getrecentv2` + `/api/cm/getoldv2`
    let send2me_id = s
        .login
        .as_ref()
        .map(|l| l.send2me_id.clone())
        .unwrap_or_default();
    let cm_targets: Vec<usize> = threads
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            !t.id.is_empty()
                && (t.is_group
                    || t.name.contains("Cloud của tôi")
                    || (!send2me_id.is_empty() && t.id == send2me_id))
        })
        .map(|(i, _)| i)
        .collect();
    let total_cm = cm_targets.len().max(1);
    for (pos, tidx) in cm_targets.into_iter().enumerate() {
        if send_phone_prompt && PHONE_SYNC_CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let (tid, tname) = {
            let t = &threads[tidx];
            (t.id.clone(), t.name.clone())
        };
        let frac = 0.70 + 0.25 * ((pos + 1) as f32 / total_cm as f32);
        on_progress(
            frac,
            format!("☁️ Đang đồng bộ lịch sử: {tname} ({}/{total_cm})…", pos + 1),
        );
        match chat::get_cloud_messages(s, &tid, "0", false, PAGE).await {
            Ok(response) => {
                chat::merge_group_history(&mut threads[tidx], &response);
                let (has_more, is_old, last_msg_id) = chat::parse_cloud_page_meta(&response);
                if has_more {
                    if let Some(oldest) = last_msg_id.or_else(|| next_cursor(&threads[tidx], "")) {
                        match chat::get_cloud_messages(s, &tid, &oldest, is_old, PAGE).await {
                            Ok(old_response) => {
                                chat::merge_group_history(&mut threads[tidx], &old_response);
                            }
                            Err(error) if chat::is_cloud_stop_retry(&error) => {}
                            Err(error) => warnings.push(format!(
                                "Tải trang lịch sử Cloud/Nhóm: {}",
                                sync_error_summary(&error)
                            )),
                        }
                    } else {
                        warnings.push(
                            "Cloud/Nhóm: máy chủ báo còn lịch sử nhưng không có mốc phân trang"
                                .into(),
                        );
                    }
                }
            }
            Err(error) if chat::is_cloud_stop_retry(&error) => {}
            Err(error) => warnings.push(format!(
                "Tải lịch sử Cloud/Nhóm: {}",
                sync_error_summary(&error)
            )),
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    // Phase 5: Resolve contact/group display names, deduplicate, and persist to per-account SQLite & cache
    let uin_str = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
    let db_path = store::db_path_for_account(&uin_str);
    on_progress(
        0.96,
        "Đang lưu tin nhắn trên máy…".to_owned(),
    );
    chat::resolve_thread_names(s, threads).await;
    chat::deduplicate_threads(threads, None);

    let mut snapshot = threads.clone();
    let db_path_clone = db_path.clone();
    let (db_added, hydrated_threads, persisted_threads) = tokio::task::spawn_blocking(move || -> Result<_> {
        let mut st = MessageStore::open(&db_path_clone)?;
        let n = persist_snapshot(&mut st, &mut snapshot, operation)?;
        Ok((n, snapshot, st.persisted_conversation_count()?))
    })
    .await??;
    *threads = hydrated_threads;
    chat::resolve_thread_names(s, threads).await;
    chat::deduplicate_threads(threads, None);
    if !chat::try_save_threads_cache_for(&uin_str, threads, operation) {
        warnings.push("Đã lưu SQLite nhưng chưa ghi được bộ nhớ đệm hội thoại.".into());
    }
    // Hydrating existing history after restart never counts as a new insertion.
    let added = db_added + mobile_added;
    let active_threads = threads.iter().filter(|t| !t.messages.is_empty()).count();
    let final_msg = if !warnings.is_empty() {
        format!(
            "⚠️ Đồng bộ chưa đầy đủ: +{added} tin nhắn (đã lưu {persisted_threads} hội thoại có tin, đã nạp {active_threads}), {} lỗi tải dữ liệu (vd. {})",
            warnings.len(),
            warnings[0]
        )
    } else if let Some(Err(error)) = &phone_result {
        format!("Đồng bộ chưa đầy đủ. {error}")
    } else {
        format!("Đã cập nhật {added} tin nhắn. Đã lưu {persisted_threads} hội thoại có tin, đã nạp {active_threads}.")
    };
    on_progress(1.0, final_msg);
    Ok(PhoneSyncReport {
        added,
        active_threads,
        persisted_threads,
        phone_result,
        warnings,
    })
}

/// A structurally checked Sync V1 directory and its concatenated file contents.
pub struct MobileBackup {
    /// Display names and byte lengths in payload order, never filesystem paths.
    pub files: Vec<(String, usize)>,
    /// Decompressed bytes whose length matches the directory.
    pub payload: Vec<u8>,
}

/// Parse the decrypted Android container before staging any files.
///
/// # Errors
/// Rejects unknown prefixes, malformed directories and inconsistent XZ data.
pub fn decode_mobile_backup(bytes: &[u8]) -> Result<MobileBackup> {
    use BackupFailure::{Decompress, Directory};
    let (files, expected, input) = read_mobile_directory(bytes).map_err(|_| Directory)?;
    // Encryption may leave padding after the XZ stream.
    anyhow::ensure!(input.starts_with(b"\xfd7zXZ\0"), Decompress);
    let end = input.windows(2).rposition(|w| w == b"YZ").ok_or(Decompress)? + 2;
    let mut payload = Vec::new();
    lzma_rs::xz_decompress(&mut std::io::Cursor::new(&input[..end]), &mut payload)
        .map_err(|_| Decompress)?;
    anyhow::ensure!(payload.len() == expected, Decompress);
    Ok(MobileBackup { files, payload })
}

type MobileDirectory<'a> = (Vec<(String, usize)>, usize, &'a [u8]);

fn read_mobile_directory(bytes: &[u8]) -> Result<MobileDirectory<'_>> {
    use std::io::Read;

    fn read_size(input: &mut &[u8]) -> Result<usize> {
        let mut word = [0; 4];
        input.read_exact(&mut word).context("Thiếu dữ liệu trong danh mục V1.")?;
        Ok(u32::from_be_bytes(word) as usize)
    }

    // Only these two prefixes are evidenced. See re-notes/android-zdb4.md.
    anyhow::ensure!(
        bytes.starts_with(b"ZDB4.0\0") || bytes.starts_with(b"ZDB4.0\x02"),
        "Chưa hỗ trợ định dạng gói đồng bộ V1."
    );
    let mut input = bytes.get(14..).context("Thiếu phần đầu gói V1.")?;
    let count = read_size(&mut input)?;
    anyhow::ensure!(count <= input.len() / 8, "Danh mục V1 không hợp lệ.");
    let mut files = Vec::new();
    let mut expected = 0usize;
    for _ in 0..count {
        let len = read_size(&mut input)?;
        let (raw, rest) = input.split_at_checked(len).context("Tên tệp V1 bị cắt ngắn.")?;
        input = rest;
        let size = read_size(&mut input)?;
        expected = expected.checked_add(size).context("Gói V1 quá lớn.")?;
        let raw_name = String::from_utf8_lossy(raw);
        let name = std::path::Path::new(raw_name.as_ref())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        files.push((name, size));
    }

    Ok((files, expected, input))
}

mod backup_failure;
pub use backup_failure::BackupFailure;

// Staged databases must also be removed on cancellation or a failed network lookup.
struct MobileBackupStage(std::path::PathBuf);

impl Drop for MobileBackupStage {
    fn drop(&mut self) {
        // Cleanup is best effort on Windows if another process still holds a handle.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Read a mapped Android conversation using the same importer as Sync V1.
/// Returns the number of inserted messages and skipped rows. A missing
/// ChatContent schema is reported separately from an empty conversation.
///
/// # Errors
/// Propagates query and transactional write failures.
pub fn import_mobile_conversation(
    conn: &rusqlite::Connection,
    store: &mut MessageStore,
    thread: &Thread,
    file_fid: Option<i64>,
    fid_to_uid: &std::collections::HashMap<i64, String>,
    owner: (&str, &str),
) -> Result<Option<(usize, usize)>> {
    let (my_uid, my_name) = owner;
    let mut total_imported = 0;
    let mut unreadable = 0;
    let Ok(mut stmt) = conn.prepare(
        "SELECT SenderId, CliMsgId, GlbMsgId, MsgType, TimeStamp, MsgContent, BinNet
         FROM ChatContent ORDER BY TimeStamp ASC",
    ) else {
        return Ok(None);
    };
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, Option<i64>>(1)?.unwrap_or_default(),
            row.get::<_, Option<i64>>(2)?.unwrap_or_default(),
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<Vec<u8>>>(6)?,
        ))
    }).map_err(|_| BackupFailure::Conversation(0))?;
    let mut batch = Vec::with_capacity(256);
    for row in rows {
        let Ok((sender_id_num, cli_msg_id, glb_msg_id, msg_type_num, ts, content_opt, bin_net_opt)) = row else {
            unreadable += 1;
            continue;
        };
        if glb_msg_id <= 0 && cli_msg_id == 0 {
            unreadable += 1;
            continue;
        }
        let mapped_sender = fid_to_uid.get(&sender_id_num);
        let is_outgoing = mapped_sender.is_some_and(|u| !my_uid.is_empty() && u == my_uid)
            || (!thread.is_group && file_fid.is_some_and(|f| sender_id_num > 0 && sender_id_num != f));
        let sender_id = if is_outgoing {
            my_uid.to_owned()
        } else if let Some(u) = mapped_sender {
            u.clone()
        } else if !thread.is_group {
            thread.id.clone()
        } else {
            sender_id_num.to_string()
        };
        let sender_name = if is_outgoing { my_name.to_owned() } else { String::new() };

        let msg_id = if glb_msg_id > 0 {
            glb_msg_id.to_string()
        } else {
            cli_msg_id.to_string()
        };

        let mut text = content_opt.unwrap_or_default().trim().to_string();
        let mut msg_type = "webchat".to_string();

        if text.is_empty() {
            if let Some(bn) = &bin_net_opt {
                let s_latin = String::from_utf8_lossy(bn);
                if let Some(pos) = s_latin.find("maps.app.goo.gl") {
                    msg_type = "chat.link".to_string();
                    let sub = &s_latin[pos..];
                    let end_url = sub.find(['"', '}', '\\', ' ']).unwrap_or(sub.len());
                    let url = format!("https://{}", &sub[..end_url]);
                    text = format!("Tôi đang trên đường tới. Bạn có thể xem tiến độ đi đường và thời gian đến của tôi trên Maps: {url}");
                } else if msg_type_num == 10 {
                    msg_type = "chat.sticker".to_string();
                    text = "[Nhãn dán]".to_string();
                } else if msg_type_num == 3 {
                    msg_type = "chat.photo".to_string();
                    text = "[Hình ảnh]".to_string();
                } else if msg_type_num == 12 {
                    msg_type = "chat.link".to_string();
                    text = "[Liên kết]".to_string();
                }
            }
        }

        if text.is_empty() {
            if msg_type_num == 10 {
                text = "[Nhãn dán]".to_string();
            } else if msg_type_num == 3 {
                text = "[Hình ảnh]".to_string();
            } else if msg_type_num == 12 {
                text = "[Liên kết]".to_string();
            }
        }

        let sm = store::StoredMessage {
            msg_id,
            thread_id: thread.id.clone(),
            sender_id,
            sender_name,
            text,
            msg_type,
            ts,
            is_outgoing,
            raw_json: String::new(),
        };

        batch.push(sm);
        if batch.len() == 256 {
            total_imported += store.persist_mobile_batch(thread, &batch, None)
                .map_err(|_| BackupFailure::Storage(total_imported))?;
            batch.clear();
        }
    }
    if !batch.is_empty() {
        total_imported += store.persist_mobile_batch(thread, &batch, None)
                .map_err(|_| BackupFailure::Storage(total_imported))?;
    }
    Ok(Some((total_imported, unreadable)))
}

/// Download, decrypt, decompress and ingest a mobile backup container (.db.crypt)
/// into `accounts/<uin>_history.db` and hydrate `accounts/<uin>_threads.json`.
pub async fn import_mobile_backup_container(
    s: &Session,
    url: &str,
    encrypted_key: &str,
) -> Result<usize> {
    use aes::cipher::{BlockDecryptMut, KeyIvInit};
    use base64::Engine;
    use rusqlite::Connection;
    use serde_json::json;
    use std::collections::{HashMap, HashSet};

    use BackupFailure::{Conversation, Decrypt, Download, Mapping, Staging, Storage};
    anyhow::ensure!(!url.trim().is_empty(), Download);
    let (priv_key, _) = get_sync_keys().ok_or(Decrypt)?;
    anyhow::ensure!(!encrypted_key.is_empty(), Decrypt);
    let enc_bytes = base64::engine::general_purpose::STANDARD
        .decode(encrypted_key).map_err(|_| Decrypt)?;
    let raw_key = zeroize::Zeroizing::new(
        priv_key.pkcs1v15_decrypt(&enc_bytes).map_err(|_| Decrypt)?,
    );

    let uin = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
    let sek = s.zpw_sek.clone().unwrap_or_default();
    let cookie_hdr = format!("zpw_sek={sek}; zpw_uin={uin}");

    let resp = s
        .http
        .get(url)
        .header("Cookie", cookie_hdr)
        .header("User-Agent", "ZaloPC-win32-26.11.12")
        .send()
        .await
        .map_err(|err| {
            let failure = if err.is_timeout() {
                BackupFailure::DownloadTimeout
            } else if err.is_builder() {
                Download
            } else {
                BackupFailure::DownloadTransport
            };
            anyhow::Error::new(err.without_url()).context(failure)
        })?;
    if !resp.status().is_success() {
        return Err(match resp.status().as_u16() {
            401 | 403 => BackupFailure::DownloadDenied,
            429 => BackupFailure::DownloadLimited,
            404 | 410 => BackupFailure::DownloadMissing,
            _ => BackupFailure::DownloadHttp,
        }.into());
    }
    let crypt_data = resp.bytes().await.map_err(|err| {
        if err.is_timeout() {
            BackupFailure::DownloadTimeout
        } else {
            BackupFailure::DownloadBody
        }
    })?;
    anyhow::ensure!(crypt_data.len() >= 48, BackupFailure::DownloadShort);

    // Implicit rejection can return synthetic plaintext. Fetch the container
    // before checking the decrypted key length so the request cannot expose it.
    let key_prefix = raw_key.get(..16).ok_or(Decrypt)?;
    let aes_key = zeroize::Zeroizing::new(
        key_prefix
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<String>(),
    );
    drop(raw_key);
    type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

    let chunk_size = 65536;
    let iv_zero = [0u8; 16];
    let mut decrypted = Vec::with_capacity(crypt_data.len());

    for chunk in crypt_data.chunks(chunk_size) {
        let rem = chunk.len() % 16;
        let aligned_len = chunk.len() - rem;
        let mut buf = chunk[..aligned_len].to_vec();

        let dec = Aes256CbcDec::new(aes_key.as_bytes().into(), &iv_zero.into());
        dec.decrypt_padded_mut::<cipher::block_padding::NoPadding>(&mut buf)
            .map_err(|_| Decrypt)?;

        decrypted.extend_from_slice(&buf);
        if rem > 0 {
            decrypted.extend_from_slice(&chunk[aligned_len..]);
        }
    }

    let MobileBackup { files: toc, payload } = decode_mobile_backup(&decrypted)?;
    drop(decrypted);
    let mut fids = Vec::new();
    let mut gids = Vec::new();
    for (name, _) in &toc {
        let stem = name.trim_end_matches(".db");
        if let Some(group) = stem.strip_prefix("group_") {
            if let Ok(gid) = group.parse::<i64>() {
                gids.push(gid);
            }
        } else if let Ok(fid) = stem.parse::<i64>() {
            fids.push(fid);
        }
    }

    let temp_dir = std::env::temp_dir().join(format!(
        "ctdozlite_sync_{}",
        crate::param_cipher::random_hex(8)
    ));
    std::fs::create_dir(&temp_dir).map_err(|_| Staging)?;
    let stage = MobileBackupStage(temp_dir);

    let mut curr_offset = 0;
    let mut extracted_files: Vec<(String, std::path::PathBuf, Option<i64>, bool)> = Vec::new();
    let mut seen_fids: HashSet<i64> = fids.iter().copied().collect();
    let mut all_fids: Vec<i64> = fids.clone();

    for (index, (name, size)) in toc.iter().enumerate() {
        let db_bytes = &payload[curr_offset..curr_offset + size];
        curr_offset += size;
        if name.is_empty() {
            continue;
        }
        let stem = name.trim_end_matches(".db");
        let is_group_db = stem.starts_with("group_");
        let file_fid = if is_group_db {
            None
        } else {
            stem.parse::<i64>().ok()
        };
        let temp_db_path = stage.0.join(format!("{index}.db"));
        std::fs::write(&temp_db_path, db_bytes).map_err(|_| Staging)?;
        if let Ok(conn) = Connection::open(&temp_db_path) {
            if let Ok(mut stmt) =
                conn.prepare("SELECT DISTINCT SenderId FROM ChatContent WHERE SenderId > 0")
            {
                if let Ok(rows) = stmt.query_map([], |row| row.get::<_, i64>(0)) {
                    for sid in rows.flatten() {
                        if sid > 0 && seen_fids.insert(sid) {
                            all_fids.push(sid);
                        }
                    }
                }
            }
        }
        extracted_files.push((name.clone(), temp_db_path, file_fid, is_group_db));
    }

    let mut fid_to_uid: HashMap<i64, String> = HashMap::new();
    let mut id_map: HashMap<String, String> = HashMap::new();
    let fid_chunks: Vec<&[i64]> = if all_fids.is_empty() {
        Vec::new()
    } else {
        all_fids.chunks(200).collect()
    };
    let gid_chunks: Vec<&[i64]> = if gids.is_empty() {
        Vec::new()
    } else {
        gids.chunks(200).collect()
    };
    let n_calls = fid_chunks.len().max(gid_chunks.len());
    for i in 0..n_calls {
        let f_slice = fid_chunks.get(i).copied().unwrap_or(&[]);
        let g_slice = gid_chunks.get(i).copied().unwrap_or(&[]);
        let noise_body = json!({
            "fids": f_slice,
            "gids": g_slice
        });
        let enc_params = s.encoded_params(&noise_body).map_err(|_| Mapping(0))?;
        let znoise_url = format!("https://zwid.api.zalo.me/api/znoise?{}", s.common_params());
        let resp = s.post_form(&znoise_url, format!("params={enc_params}")).await.map_err(|_| Mapping(0))?;
        let dec = s.maybe_decrypt(resp, s.session_key_bytes()).await;
        if let Some(data) = dec.get("data") {
            if let Some(arr) = data.get("fids").and_then(|v| v.as_array()) {
                for (fid, thread_id_val) in f_slice.iter().zip(arr.iter()) {
                    if let Some(tid) = thread_id_val.as_str() {
                        let tid_str = tid.trim().to_string();
                        if !tid_str.is_empty() {
                            fid_to_uid.insert(*fid, tid_str.clone());
                            if fids.contains(fid) {
                                id_map.insert(format!("{fid}.db"), tid_str);
                            }
                        }
                    }
                }
            }
            if let Some(arr) = data.get("gids").and_then(|v| v.as_array()) {
                for (gid, thread_id_val) in g_slice.iter().zip(arr.iter()) {
                    if let Some(tid) = thread_id_val.as_str() {
                        let tid_str = tid.trim().to_string();
                        if !tid_str.is_empty() {
                            id_map.insert(format!("group_{gid}.db"), tid_str);
                        }
                    }
                }
            }
        }
    }

    let db_path = crate::store::db_path_for_account(&uin);
    let mut store = crate::store::MessageStore::open(&db_path).map_err(|_| Storage(0))?;

    let my_uid = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
    let my_name = s.login.as_ref().map(|l| l.display_name.clone()).unwrap_or_else(|| "Tôi".into());
    let mut cached_threads = crate::chat::load_threads_cache_for(&uin);
    let mut total_imported = 0;
    let mut opened = 0;
    let mut unreadable = 0;
    let mut unmapped = 0;

    for (name, temp_db_path, file_fid, is_group_db) in extracted_files {
        let Some(thread_id) = id_map.get(&name).filter(|id| !id.is_empty() && *id != "0").cloned() else {
            if is_group_db || file_fid.is_some() {
                unmapped += 1;
            }
            continue;
        };

        let Ok(conn) = Connection::open(&temp_db_path) else {
            unreadable += 1;
            continue;
        };

        let thread = Thread { id: thread_id, is_group: is_group_db, ..Default::default() };
        match import_mobile_conversation(
            &conn, &mut store, &thread, file_fid, &fid_to_uid, (&my_uid, &my_name),
        ).map_err(|error| match error.downcast_ref::<BackupFailure>() {
            Some(Storage(n)) => Storage(total_imported + n),
            _ => Conversation(total_imported),
        })? {
            Some((inserted, skipped)) => {
                opened += 1;
                total_imported += inserted;
                unreadable += skipped;
            }
            None => unreadable += 1,
        }
    }

    drop(stage);

    store.hydrate_threads(&mut cached_threads, 50).map_err(|_| Storage(total_imported))?;
    crate::chat::save_threads_cache_for(&uin, &cached_threads);
    anyhow::ensure!(unmapped == 0, Mapping(total_imported));
    anyhow::ensure!(opened > 0 && unreadable == 0, Conversation(total_imported));

    Ok(total_imported)
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct SyncV2Keys {
    pub ik_pub: String,
    pub ik_priv: String,
    pub ek_pub: String,
    pub ek_priv: String,
}

#[derive(Debug, Clone)]
struct SyncV2KeysRaw {
    ik_pub: Vec<u8>,
    ik_priv: Vec<u8>,
    ek_pub: Vec<u8>,
    ek_priv: Vec<u8>,
}

/// Khóa Sync V2 ed25519 của phiên hiện tại (raw bytes, giữ trong bộ nhớ).
static CURRENT_V2_KEYS: std::sync::Mutex<Option<SyncV2KeysRaw>> = std::sync::Mutex::new(None);

#[cfg(not(feature = "history-sync-v2"))]
pub fn generate_sync_v2_keys_for(_uin: &str) -> Result<SyncV2Keys> {
    anyhow::bail!("Bản này dùng Sync V1 và không có bộ giải mã Sync V2")
}

#[cfg(feature = "history-sync-v2")]
pub fn generate_sync_v2_keys_for(uin: &str) -> Result<SyncV2Keys> {
    // wasmtime host (không cần Node.js). scripts/sync_v2_helper.js chỉ còn
    // là tài liệu tham khảo cho luồng JS gốc (deprecated path).
    // QUAN TRỌNG (đúng Zalo PC `genSyncKeyPair`): ik là IDENTITY key cố định
    // của tài khoản (lưu `accounts/<uin>/sync_identity.json`, gen 1 lần duy nhất),
    // chỉ ek là ephemeral (gen mới mỗi lần sync). Gen ik mới mỗi lần khiến điện
    // thoại thấy key lạ → văng app khi bấm vào thông báo đồng bộ.
    let host = crate::zproto_host::ZprotoHost::load()?;
    let (ik_pub, ik_priv) = load_or_create_identity_key(&host, uin)?;
    let (ek_pub, ek_priv) = host.generate_keypair()?;
    use base64::Engine;
    let keys = SyncV2Keys {
        ik_pub: base64::engine::general_purpose::STANDARD.encode(&ik_pub),
        ik_priv: hex_encode(&ik_priv),
        ek_pub: base64::engine::general_purpose::STANDARD.encode(&ek_pub),
        ek_priv: hex_encode(&ek_priv),
    };
    if let Ok(mut g) = CURRENT_V2_KEYS.lock() {
        *g = Some(SyncV2KeysRaw { ik_pub, ik_priv, ek_pub: ek_pub.clone(), ek_priv });
    }
    Ok(keys)
}

pub fn generate_sync_v2_keys() -> Result<SyncV2Keys> {
    let uin = crate::account_manager::active_uin();
    generate_sync_v2_keys_for(&uin)
}

fn hex_encode(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

/// Đọc identity key từ `accounts/<uin>/sync_identity.json`, gen mới + lưu nếu chưa có.
#[cfg(feature = "history-sync-v2")]
fn load_or_create_identity_key(
    host: &crate::zproto_host::ZprotoHost,
    uin: &str,
) -> Result<(Vec<u8>, Vec<u8>)> {
    use base64::Engine;
    let path = crate::account_manager::sync_identity_path_for(uin);
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            let dec = |k: &str| {
                v.get(k)
                    .and_then(|x| x.as_str())
                    .and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok())
            };
            if let (Some(pubk), Some(privk)) = (dec("public_key"), dec("private_key")) {
                if pubk.len() == 33 && privk.len() == 32 {
                    return Ok((pubk, privk));
                }
            }
        }
    }
    let (pubk, privk) = host.generate_keypair()?;
    let doc = serde_json::json!({
        "public_key": base64::engine::general_purpose::STANDARD.encode(&pubk),
        "private_key": base64::engine::general_purpose::STANDARD.encode(&privk),
    });
    let text = serde_json::to_string_pretty(&doc).unwrap_or_default();
    let _ = crate::data_dir::write_private_atomic(&path, text.as_bytes());
    Ok((pubk, privk))
}
/// Kết quả giải mã metadata Sync V2: session id để đối chiếu với event batch.
#[derive(Debug, Default)]
pub struct SyncV2Meta {
    pub session_id: String,
    pub sender_identity: String,
}

pub async fn import_sync_v2_meta(s: &Session, url: &str) -> Result<SyncV2Meta> {
    let owner = v2::current().context("Thiếu phiên V2.")?;
    import_owned_v2_meta(s, url, &owner).await
}

#[cfg(not(feature = "history-sync-v2"))]
pub(crate) async fn import_owned_v2_meta(_s: &Session, _url: &str, _owner: &V2Attempt) -> Result<SyncV2Meta> {
    anyhow::bail!("Bản này dùng Sync V1 và không có bộ giải mã Sync V2")
}

#[cfg(feature = "history-sync-v2")]
pub(crate) async fn import_owned_v2_meta(s: &Session, url: &str, owner: &V2Attempt) -> Result<SyncV2Meta> {
    anyhow::ensure!(owner.live() && s.background_allowed(), "Đã dừng đồng bộ V2.");
    let uin = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
    let sek = s.zpw_sek.clone().unwrap_or_default();
    let cookie_hdr = format!("zpw_sek={sek}; zpw_uin={uin}");

    let resp = s
        .http
        .get(url)
        .header("Cookie", cookie_hdr)
        .header("User-Agent", "ZaloPC-win32-26.11.12")
        .send()
        .await?;

    if !resp.status().is_success() {
        anyhow::bail!("failed to download v2 meta: HTTP {}", resp.status());
    }

    let bytes = resp.bytes().await?;
    // wasmtime host (không cần Node.js). Keys phải tồn tại trong bộ nhớ tiến
    // trình (generate_sync_v2_keys đã chạy trước khi request sync).
    anyhow::ensure!(owner.live(), "Đã dừng đồng bộ V2.");
    let keys = owner.keys.as_ref().context("Thiếu khóa V2.")?;
    let host = crate::zproto_host::ZprotoHost::load()?;
    let mut session_record: Option<Vec<u8>> = None;
    let mut last: Option<crate::zproto_host::DecryptedMeta> = None;
    for chunk in crate::zproto_host::split_frames(&bytes)? {
        let m = host.decrypt_metadata(&chunk, &keys.ik_pub, &keys.ik_priv, &keys.ek_priv, session_record.as_deref())?;
        if m.session_id.trim().is_empty() || last.as_ref().is_some_and(|v| v.session_id != m.session_id) {
            record(Event::SyncCorrelationMissing);
            anyhow::bail!("Thiếu định danh phiên V2 nhất quán.");
        }
        session_record = Some(m.session_record.clone());
        last = Some(m);
    }
    let m = last.ok_or_else(|| anyhow::anyhow!("metadata rỗng"))?;
    anyhow::ensure!(owner.live() && !m.session_record.is_empty(), "Phiên V2 không hợp lệ.");
    *owner.session.lock().map_err(|_| anyhow::anyhow!("Thiếu phiên V2."))? =
        Some((m.session_id.clone(), m.session_record));
    Ok(SyncV2Meta {
        session_id: m.session_id,
        sender_identity: m.sender_identity,
    })
}


pub fn current_v2_keys() -> Result<SyncV2Keys> {
    use base64::Engine;
    let raw = current_v2_keys_raw()?;
    Ok(SyncV2Keys {
        ik_pub: base64::engine::general_purpose::STANDARD.encode(&raw.ik_pub),
        ik_priv: hex_encode(&raw.ik_priv),
        ek_pub: base64::engine::general_purpose::STANDARD.encode(&raw.ek_pub),
        ek_priv: hex_encode(&raw.ek_priv),
    })
}

fn current_v2_keys_raw() -> Result<SyncV2KeysRaw> {
    CURRENT_V2_KEYS
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .ok_or_else(|| anyhow::anyhow!("chưa có khóa Sync V2 — gọi generate_sync_v2_keys trước"))
}

pub(crate) fn activate_v2(id: &str) -> Result<()> {
    let partitions = NOISED_TO_THREAD_ID.lock().map_err(|_| anyhow::anyhow!("Thiếu ánh xạ hội thoại."))?.clone();
    v2::install(id, current_v2_keys_raw()?, partitions)
}

pub fn sync_v2_inflight_count() -> usize {
    usize::from(v2::current().is_some_and(|owner| owner.busy()))
}

static DISPOSED: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<[u8; 32]>>> =
    std::sync::LazyLock::new(Default::default);

mod backup_registry;
pub use backup_registry::BackupRegistry;

pub(crate) static BACKUP_REGISTRY: std::sync::LazyLock<BackupRegistry> =
    std::sync::LazyLock::new(BackupRegistry::default);

static NOISED_TO_THREAD_ID: std::sync::LazyLock<
    std::sync::Mutex<PartitionMap>,
> = std::sync::LazyLock::new(Default::default);

/// Xóa toàn bộ state/key đồng bộ điện thoại trong bộ nhớ khi chuyển/đăng xuất tài khoản.
pub fn reset_for_account_switch() {
    V1Control::reset();
    set_latest_mobile_temp_key("");
    set_last_phone_sync_error(None);
    clear_sync_keys();
    if let Ok(mut g) = CURRENT_V2_KEYS.lock() {
        *g = None;
    }
    if let Some(owner) = v2::current() {
        v2::retire(&owner);
    }
    if let Ok(mut m) = NOISED_TO_THREAD_ID.lock() {
        m.clear();
    }
    if let Ok(mut s) = DISPOSED.lock() {
        s.clear();
    }
    BACKUP_REGISTRY.reset();
}

type PartitionMap = std::collections::HashMap<String, Option<(String, bool)>>;

/// Replace the lookup snapshot. A bare ID shared by two namespaces is ambiguous.
pub fn record_sync_v2_partition_map(entries: &[(String, String, bool)]) {
    let mut next = PartitionMap::new();
    for (noised, real, group) in entries {
        let (id, target) = (noised.trim(), real.trim());
        if id.is_empty() || target.is_empty() {
            continue;
        }
        let prefix = if *group { "group/" } else { "oneone/" };
        for key in [id.to_owned(), format!("{prefix}{id}")] {
            let value = (target.to_owned(), *group);
            let slot = next.entry(key).or_insert_with(|| Some(value.clone()));
            if slot.as_ref() != Some(&value) {
                *slot = None;
            }
        }
    }
    if let Ok(mut map) = NOISED_TO_THREAD_ID.lock() {
        *map = next;
    }
}

/// Never substitute a bare group mapping for an explicit direct partition or vice versa.
/// An empty target signals a conflict that must not reach persistence.
pub fn map_sync_v2_partition_id(raw: &str) -> (String, Option<bool>) {
    let Ok(map) = NOISED_TO_THREAD_ID.lock() else { return (String::new(), None) };
    map_partition(&map, raw)
}

fn map_partition(map: &PartitionMap, raw: &str) -> (String, Option<bool>) {
    let id = raw.trim();
    let (bare, hint) = if let Some(value) = id.strip_prefix("group/") {
        (value, Some(true))
    } else if let Some(value) = id.strip_prefix("oneone/") {
        (value, Some(false))
    } else {
        (id, None)
    };
    match map.get(id) {
        Some(Some((real, group))) => (real.clone(), Some(*group)),
        Some(None) => (String::new(), None),
        None if hint.is_some() && map.contains_key(bare) => (String::new(), None),
        None => (bare.to_owned(), hint),
    }
}

/// Saturation suppresses further stale acknowledgements without touching active batches.
pub fn mark_stale_sync_v2_disposed(sync_id: &str) -> bool {
    use sha2::{Digest, Sha256};
    if sync_id.trim().is_empty() {
        return false;
    }
    DISPOSED.lock().is_ok_and(|mut set| {
        set.len() < 2048 && set.insert(Sha256::digest(sync_id.as_bytes()).into())
    })
}

#[derive(Debug, Default, Clone)]
pub struct ParsedProtoAttach {
    pub attach_type: Option<String>,
    pub ext_info: Option<String>,
    pub action: Option<String>,
    pub params: Option<String>,
    pub title: Option<String>,
    pub href: Option<String>,
    pub thumb: Option<String>,
    pub description: Option<String>,
    pub cat_id: Option<i32>,
    pub id: Option<i32>,
    pub child_number: Option<i32>,
    pub remains: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct ParsedProtoQuote {
    pub owner_id: String,
    pub from_d: String,
    pub cli_msg_id: u64,
    pub global_msg_id: String,
    pub msg: String,
}

#[derive(Debug, Default)]
pub struct ParsedProtoMsg {
    pub sender_id: String,
    pub client_id: u64,
    pub msg_status: i32,
    pub msg_type: i32,
    pub timestamp: u64,
    pub global_id: String,
    pub content: String,
    pub attaches: Vec<ParsedProtoAttach>,
    pub quote: Option<ParsedProtoQuote>,
}

#[derive(Debug, Default)]
pub struct ParsedProtoPartition {
    pub id: String,
    pub messages: Vec<ParsedProtoMsg>,
}

fn parse_vli(buf: &[u8], mut offset: usize) -> Option<(u64, usize)> {
    let mut result: u64 = 0;
    let mut shift = 0;
    while offset < buf.len() {
        let b = buf[offset];
        offset += 1;
        if shift == 63 && b > 1 { return None; }
        result |= ((b & 0x7F) as u64) << shift;
        if (b & 0x80) == 0 {
            return Some((result, offset));
        }
        shift += 7;
        if shift >= 64 { return None; }
    }
    None
}

fn parse_proto_attach(buf: &[u8]) -> Option<ParsedProtoAttach> {
    let mut att = ParsedProtoAttach::default();
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match wire_type {
            0 => {
                let (val, next) = parse_vli(buf, offset)?;
                offset = next;
                match field_num {
                    9 => att.cat_id = Some(val as i32),
                    10 => att.id = Some(val as i32),
                    11 => att.child_number = Some(val as i32),
                    _ => {}
                }
            }
            2 => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                let s = String::from_utf8_lossy(&buf[offset..offset + len]).into_owned();
                offset += len;
                match field_num {
                    1 => att.attach_type = Some(s),
                    2 => att.ext_info = Some(s),
                    3 => att.action = Some(s),
                    4 => att.params = Some(s),
                    5 => att.title = Some(s),
                    6 => att.href = Some(s),
                    7 => att.thumb = Some(s),
                    8 => att.description = Some(s),
                    12 => att.remains = Some(s),
                    _ => {}
                }
            }
            1 => offset += 8,
            5 => offset += 4,
            _ => return None,
        }
    }
    Some(att)
}

fn parse_proto_quote(buf: &[u8]) -> Option<ParsedProtoQuote> {
    let mut q = ParsedProtoQuote::default();
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match wire_type {
            0 => {
                let (val, next) = parse_vli(buf, offset)?;
                offset = next;
                if field_num == 5 {
                    q.cli_msg_id = val;
                }
            }
            2 => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) {
                    return None;
                }
                let s = String::from_utf8_lossy(&buf[offset..offset + len]).into_owned();
                offset += len;
                match field_num {
                    2 => q.owner_id = s,
                    4 => q.from_d = s,
                    6 => q.global_msg_id = s,
                    7 => q.msg = s,
                    _ => {}
                }
            }
            1 => offset += 8,
            5 => offset += 4,
            _ => return None,
        }
    }
    Some(q)
}

fn parse_proto_metadata(buf: &[u8]) -> Option<(Vec<ParsedProtoAttach>, Option<ParsedProtoQuote>)> {
    let mut attaches = Vec::new();
    let mut quote = None;
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match wire_type {
            0 => {
                let (_, next) = parse_vli(buf, offset)?;
                offset = next;
            }
            2 => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                if field_num == 1 {
                    if let Some(att) = parse_proto_attach(&buf[offset..offset + len]) {
                        attaches.push(att);
                    }
                } else if field_num == 4 {
                    if let Some(q) = parse_proto_quote(&buf[offset..offset + len]) {
                        quote = Some(q);
                    }
                }
                offset += len;
            }
            1 => offset += 8,
            5 => offset += 4,
            _ => return None,
        }
    }
    Some((attaches, quote))
}

fn parse_message(buf: &[u8]) -> Option<ParsedProtoMsg> {
    let mut msg = ParsedProtoMsg::default();
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match wire_type {
            0 => {
                let (val, next) = parse_vli(buf, offset)?;
                offset = next;
                match field_num {
                    2 => msg.client_id = val,
                    3 => msg.msg_status = val as i32,
                    4 => msg.msg_type = val as i32,
                    5 => msg.timestamp = val,
                    _ => {}
                }
            }
            2 => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                let bytes = &buf[offset..offset + len];
                offset += len;
                match field_num {
                    1 => msg.sender_id = String::from_utf8_lossy(bytes).into_owned(),
                    6 => msg.global_id = String::from_utf8_lossy(bytes).into_owned(),
                    7 => msg.content = String::from_utf8_lossy(bytes).into_owned(),
                    8 => {
                        if let Some((atts, q)) = parse_proto_metadata(bytes) {
                            msg.attaches.extend(atts);
                            if q.is_some() {
                                msg.quote = q;
                            }
                        }
                    }
                    _ => {}
                }
            }
            1 => offset += 8,
            5 => offset += 4,
            _ => return None,
        }
    }
    (offset == buf.len()).then_some(msg)
}

fn parse_partition(buf: &[u8]) -> Option<ParsedProtoPartition> {
    let mut part = ParsedProtoPartition::default();
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (1, 2) => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                part.id = String::from_utf8_lossy(&buf[offset..offset + len]).into_owned();
                offset += len;
            }
            (2, 2) => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                part.messages.push(parse_message(&buf[offset..offset + len])?);
                offset += len;
            }
            (_, 0) => {
                let (_, next) = parse_vli(buf, offset)?;
                offset = next;
            }
            (_, 2) => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next.checked_add(usize::try_from(len).ok()?)?;
                if offset > buf.len() { return None; }
            }
            _ => return None,
        }
    }
    Some(part)
}

/// Maximum decompressed size allowed for a single Sync V2 payload (64 MiB).
pub const MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

fn read_bounded_stream<R: std::io::Read>(
    mut reader: R,
    max_bytes: usize,
) -> Result<Vec<u8>, Option<usize>> {
    use std::io::Read;

    let cap = (max_bytes as u64).saturating_add(1);
    let mut out = Vec::new();
    match reader.by_ref().take(cap).read_to_end(&mut out) {
        Ok(_) => {
            if out.len() > max_bytes {
                Err(Some(max_bytes))
            } else {
                Ok(out)
            }
        }
        Err(_) => Err(None),
    }
}

/// Giải nén payload Sync V2 tự nhận dạng: zstd (`28 b5 2f fd`) / gzip (`1f 8b`) /
/// zlib (`78 xx`) / raw với giới hạn dung lượng đầu ra `max_bytes` để chặn decompression bomb.
/// Trả về `Err` khi payload nén vượt quá `max_bytes`.
pub fn try_decompress_sync_payload_with_limit(
    buf: &[u8],
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    if buf.len() >= 4 && buf[0] == 0x28 && buf[1] == 0xb5 && buf[2] == 0x2f && buf[3] == 0xfd {
        if let Ok(decoder) = zstd::stream::read::Decoder::new(std::io::Cursor::new(buf)) {
            match read_bounded_stream(decoder, max_bytes) {
                Ok(d) => return Ok(d),
                Err(Some(limit)) => {
                    return Err(format!(
                        "payload sync zstd vượt quá giới hạn giải nén ({limit} bytes)"
                    ));
                }
                Err(None) => return Ok(buf.to_vec()),
            }
        }
        return Ok(buf.to_vec());
    }
    if buf.len() >= 2 && buf[0] == 0x1f && buf[1] == 0x8b {
        match read_bounded_stream(flate2::read::GzDecoder::new(buf), max_bytes) {
            Ok(out) => return Ok(out),
            Err(Some(limit)) => {
                return Err(format!(
                    "payload sync gzip vượt quá giới hạn giải nén ({limit} bytes)"
                ));
            }
            Err(None) => return Ok(buf.to_vec()),
        }
    }
    if buf.len() >= 2 && buf[0] == 0x78 {
        match read_bounded_stream(flate2::read::ZlibDecoder::new(buf), max_bytes) {
            Ok(out) => return Ok(out),
            Err(Some(limit)) => {
                return Err(format!(
                    "payload sync zlib vượt quá giới hạn giải nén ({limit} bytes)"
                ));
            }
            Err(None) => {}
        }
    }
    Ok(buf.to_vec())
}

/// Giải nén payload Sync V2 tự nhận dạng: zstd (28 b5 2f fd) / gzip (1f 8b) /
/// zlib (78 xx) / raw, giới hạn đầu ra ở [`MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES`].
/// Trả về rỗng nếu payload nén vượt giới hạn, hoặc trả nguyên bytes khi không nhận ra định dạng nén.
pub fn decompress_sync_payload(buf: &[u8]) -> Vec<u8> {
    match try_decompress_sync_payload_with_limit(buf, MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES) {
        Ok(bytes) => bytes,
        Err(msg) => {
            crate::logger::log_error("history_sync::decompress_sync_payload", &msg);
            Vec::new()
        }
    }
}

pub fn parse_sync_chunk(buf: &[u8]) -> Option<Vec<ParsedProtoPartition>> {
    let mut parts = Vec::new();
    let mut offset = 0;
    while offset < buf.len() {
        let (tag, next) = parse_vli(buf, offset)?;
        offset = next;
        let field_num = tag >> 3;
        let wire_type = tag & 0x07;
        match (field_num, wire_type) {
            (2, 2) => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next;
                let len = usize::try_from(len).ok()?;
                if len > buf.len().saturating_sub(offset) { return None; }
                parts.push(parse_partition(&buf[offset..offset + len])?);
                offset += len;
            }
            (_, 0) => {
                let (_, next) = parse_vli(buf, offset)?;
                offset = next;
            }
            (_, 2) => {
                let (len, next) = parse_vli(buf, offset)?;
                offset = next.checked_add(usize::try_from(len).ok()?)?;
                if offset > buf.len() { return None; }
            }
            _ => return None,
        }
    }
    Some(parts)
}

/// Parse bare Sync V2 call duration strings like `"0:18"`, `"0:2"`, `"1:14"`, or `"1:02:03"`.
pub(crate) fn parse_colon_duration_secs(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || !s.contains(':') {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if !parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    if parts.len() == 2 {
        let mins: u64 = parts[0].parse().ok()?;
        let secs: u64 = parts[1].parse().ok()?;
        if secs >= 60 {
            return None;
        }
        Some(mins * 60 + secs)
    } else {
        let hrs: u64 = parts[0].parse().ok()?;
        let mins: u64 = parts[1].parse().ok()?;
        let secs: u64 = parts[2].parse().ok()?;
        if mins >= 60 || secs >= 60 {
            return None;
        }
        Some(hrs * 3600 + mins * 60 + secs)
    }
}

pub(crate) fn is_raw_call_duration_text(raw: &str) -> bool {
    parse_colon_duration_secs(raw).is_some()
}

fn parse_json_obj(raw: Option<&str>) -> Option<serde_json::Map<String, serde_json::Value>> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    match serde_json::from_str::<serde_json::Value>(s).ok()? {
        serde_json::Value::Object(map) => Some(map),
        _ => None,
    }
}

fn format_highlight_msg(obj: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let msg_obj = obj.get("msg")?.as_object()?;
    let base = msg_obj
        .get("vi")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| msg_obj.get("en").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))?;
    let mut out = base.to_string();
    if let Some(arr) = obj
        .get("highLightsV2")
        .or_else(|| obj.get("highLights"))
        .and_then(|v| v.as_array())
    {
        for (idx, item) in arr.iter().enumerate() {
            if let Some(dpn) = item
                .as_object()
                .and_then(|m| m.get("dpn"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                out = out.replace(&format!("%{}$s", idx + 1), dpn);
            }
        }
    }
    Some(out)
}

/// Format canonical call bubble text (`📞 Cuộc gọi thoại ...` / `📹 Cuộc gọi video ...`)
/// from Sync V2 `Attach` metadata (`action`, `params`, `description`, and `m.content` like `"0:18"` or `""`).
pub(crate) fn format_sync_v2_call_text(
    content: &str,
    action: Option<&str>,
    params_raw: Option<&str>,
    description: Option<&str>,
    is_outgoing: bool,
) -> (String, bool, Option<u64>) {
    let params = parse_json_obj(params_raw);
    let param_u64 = |keys: &[&str]| -> Option<u64> {
        let p = params.as_ref()?;
        for k in keys {
            if let Some(v) = p.get(*k) {
                if let Some(n) = v.as_u64() {
                    return Some(n);
                }
                if let Some(i) = v.as_i64() {
                    if i >= 0 {
                        return Some(i as u64);
                    }
                }
                if let Some(s) = v.as_str().and_then(|s| s.trim().parse::<u64>().ok()) {
                    return Some(s);
                }
            }
        }
        None
    };

    let is_video = param_u64(&["calltype", "callType"]) == Some(1)
        || description.is_some_and(|d| d.to_lowercase().contains("video"))
        || content.to_lowercase().contains("video");

    let is_caller = params
        .as_ref()
        .and_then(|p| p.get("isCaller"))
        .and_then(|v| match v {
            serde_json::Value::Bool(b) => Some(*b),
            serde_json::Value::Number(n) => n.as_i64().map(|i| i != 0),
            serde_json::Value::String(s) => match s.trim() {
                "1" | "true" => Some(true),
                "0" | "false" => Some(false),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_else(|| match action {
            Some("recommened.calling") | Some("recommended.calling") => true,
            Some("recommened.receivecall") | Some("recommended.receivecall") => false,
            _ => is_outgoing,
        });

    let colon_secs = parse_colon_duration_secs(content);
    let dur_secs = param_u64(&["duration", "dur"]).or(colon_secs);
    let action_missed = action.is_some_and(|a| a.contains("misscall"));
    let reason_code = param_u64(&["reason"]);

    let is_missed = action_missed
        || matches!(dur_secs, Some(0))
        || (dur_secs.is_none() && content.trim().is_empty());

    let icon = if is_video { "📹" } else { "📞" };
    let kind_lbl = if is_video {
        "Cuộc gọi video"
    } else {
        "Cuộc gọi thoại"
    };
    let dir_lbl = if is_caller { "đi" } else { "đến" };

    let text = if is_missed {
        let reason_str = match reason_code {
            Some(1) => "Người nhận đang bận",
            Some(2) => {
                if is_caller {
                    "Người nhận không nghe máy"
                } else {
                    "Bạn bị nhỡ"
                }
            }
            Some(3) => {
                if is_caller {
                    "Người nhận từ chối"
                } else {
                    "Bạn đã từ chối"
                }
            }
            Some(4 | 5) => {
                if is_caller {
                    "Bạn đã hủy"
                } else {
                    "Bạn bị nhỡ"
                }
            }
            _ => {
                if is_caller {
                    "Bạn đã hủy"
                } else {
                    "Bạn bị nhỡ"
                }
            }
        };
        format!("{icon} {kind_lbl} {dir_lbl} (0s) — {reason_str}")
    } else if let Some(secs) = dur_secs {
        format!("{icon} {kind_lbl} {dir_lbl} ({secs}s)")
    } else {
        format!("{icon} {kind_lbl} {dir_lbl}")
    };

    (text, is_video, dur_secs)
}

fn is_sync_v2_call_attach(att: &ParsedProtoAttach, content: &str) -> bool {
    if let Some(act) = att.action.as_deref().map(str::trim) {
        if matches!(
            act,
            "recommened.calltime"
                | "recommened.misscall"
                | "recommened.calling"
                | "recommened.receivecall"
                | "recommended.calltime"
                | "recommended.misscall"
                | "recommended.calling"
                | "recommended.receivecall"
        ) {
            return true;
        }
    }
    if att.title.as_deref().map(str::trim) == Some("sendBubbleMessage") {
        return true;
    }
    if att
        .description
        .as_deref()
        .is_some_and(|d| d.trim().starts_with("Cuộc gọi"))
        && (content.trim().is_empty() || parse_colon_duration_secs(content).is_some())
    {
        return true;
    }
    false
}

/// Convert a decoded Sync V2 protobuf `ParsedProtoMsg` into a `StoredMessage` using Zalo's
/// verified archive `xi` message-type table (`0=Text`, `2=Doodle`, `3|4|31=Photo`, `6=Voice`,
/// `10=Sticker`, `12=Contact/Call/Link`, `15=OA`, `18=Location`, `19|25=Video`, `20=ChatInfo`,
/// `21=ECard`, `22=File`, `23=Gif`, `24|53=Webcontent`, `26=Poll`, `33=Delete`, `36=Undo`).
pub(crate) fn proto_attach_to_json(att: &ParsedProtoAttach) -> serde_json::Value {
    let mut obj = serde_json::Map::new();
    if let Some(ref t) = att.attach_type {
        if !t.is_empty() {
            obj.insert("type".into(), serde_json::json!(t));
        }
    }
    if let Some(ref a) = att.action {
        if !a.is_empty() {
            obj.insert("action".into(), serde_json::json!(a));
        }
    }
    if let Some(ref t) = att.title {
        if !t.is_empty() {
            obj.insert("title".into(), serde_json::json!(t));
        }
    }
    if let Some(ref d) = att.description {
        if !d.is_empty() {
            obj.insert("description".into(), serde_json::json!(d));
        }
    }
    if let Some(ref th) = att.thumb {
        if !th.is_empty() {
            obj.insert("thumb".into(), serde_json::json!(th));
        }
    }
    if let Some(ref hr) = att.href {
        if !hr.is_empty() {
            obj.insert("href".into(), serde_json::json!(hr));
        }
    }
    if let Some(ref p) = att.params {
        if !p.is_empty() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(p) {
                obj.insert("params".into(), v);
            } else {
                obj.insert("params".into(), serde_json::json!(p));
            }
        }
    }
    if let Some(ref ext) = att.ext_info {
        if !ext.is_empty() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(ext) {
                if v.get("zinstant_msg").is_some() {
                    if let Some(zm) = v.get("zinstant_msg") {
                        obj.insert("zinstant_msg".into(), zm.clone());
                    }
                } else {
                    obj.insert("extInfo".into(), v);
                }
            }
        }
    }
    if let Some(ref rem) = att.remains {
        if !rem.is_empty() {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(rem) {
                if v.get("zinstant_msg").is_some() && !obj.contains_key("zinstant_msg") {
                    if let Some(zm) = v.get("zinstant_msg") {
                        obj.insert("zinstant_msg".into(), zm.clone());
                    }
                }
                obj.insert("remains".into(), v);
            } else {
                obj.insert("remains".into(), serde_json::json!(rem));
            }
        }
    }
    serde_json::Value::Object(obj)
}

fn extract_sync_v2_oa_card(
    msg_type: i32,
    msg_type_str: &str,
    raw_content: &str,
    attaches: &[ParsedProtoAttach],
) -> Option<crate::chat::OaRichCard> {
    if matches!(
        msg_type,
        2 | 3 | 4 | 6 | 10 | 18 | 19 | 20 | 22 | 23 | 25 | 26 | 31 | 33 | 36
    ) {
        return None;
    }
    let trimmed = raw_content.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
            if let Some(card) = crate::chat::extract_oa_rich_card(msg_type_str, Some(&v)) {
                return Some(card);
            }
        }
    }
    if attaches.is_empty() {
        return None;
    }
    if msg_type == 15 || attaches.len() > 1 {
        let arr = serde_json::Value::Array(attaches.iter().map(proto_attach_to_json).collect());
        if let Some(card) = crate::chat::extract_oa_rich_card(msg_type_str, Some(&arr)) {
            return Some(card);
        }
    }
    let single = proto_attach_to_json(&attaches[0]);
    crate::chat::extract_oa_rich_card(msg_type_str, Some(&single))
}

fn decode_sync_v2_proto_message(
    partitions: &PartitionMap,
    m: ParsedProtoMsg,
    thread_id: &str,
    uin: &str,
    my_name: &str,
    peer_thread_name: &str,
) -> crate::store::StoredMessage {
    let (mapped_sender, group) = map_partition(partitions, &m.sender_id);
    let mapped_sender = if group == Some(true) || mapped_sender.is_empty() {
        m.sender_id.clone()
    } else {
        mapped_sender
    };
    let is_outgoing = (!uin.is_empty()) && (mapped_sender == uin || m.sender_id == uin);
    let sender_name = if is_outgoing {
        my_name.to_string()
    } else {
        peer_thread_name.to_string()
    };
    let real_sender_id = if is_outgoing {
        uin.to_string()
    } else if !mapped_sender.trim().is_empty() {
        mapped_sender
    } else {
        thread_id.to_string()
    };
    let msg_id = if !m.global_id.is_empty() && m.global_id != "0" {
        m.global_id
    } else {
        m.client_id.to_string()
    };

    let mut msg_type_str = match m.msg_type {
        0 | 1 => "chat.text",
        2 => "chat.doodle",
        3 | 4 | 31 => "chat.photo",
        6 => "chat.voice",
        10 => "chat.sticker",
        12 => "chat.recommended",
        15 => "chat.list.action",
        18 => "chat.location.new",
        19 => "chat.video.msg",
        20 => "chat.system",
        21 | 24 => "chat.webcontent",
        22 => "share.file",
        23 => "chat.gif",
        25 => "chat.video.live.msg",
        26 => "group.poll",
        33 => "chat.delete",
        36 => "chat.undo",
        53 => "chat.webcontent.v2",
        _ => "chat.text",
    };

    let mut text = m.content;
    let attaches = m.attaches;
    let raw_content_snapshot = text.clone();
    let mut raw_meta = serde_json::Map::new();
    let att_opt = attaches.first().cloned();
    let mut is_call_bubble = false;

    if let Some(ref att) = att_opt {
        if is_sync_v2_call_attach(att, &text) {
            is_call_bubble = true;
            let (call_txt, is_video, dur_opt) = format_sync_v2_call_text(
                &text,
                att.action.as_deref(),
                att.params.as_deref(),
                att.description.as_deref(),
                is_outgoing,
            );
            text = call_txt;
            msg_type_str = "chat.ecall";
            raw_meta.insert("call_bubble".into(), serde_json::json!(true));
            raw_meta.insert("is_video".into(), serde_json::json!(is_video));
            if let Some(dur) = dur_opt {
                raw_meta.insert("duration".into(), serde_json::json!(dur));
            }
        } else if m.msg_type == 12
            && att.action.as_deref().is_some_and(crate::chat::contact::is_contact_action)
        {
            let card = crate::chat::contact::Card::from_fields(
                att.title.as_deref(), att.description.as_deref(), att.thumb.as_deref(),
            );
            msg_type_str = "chat.contact";
            text = card.summary();
            for (key, value) in [
                ("link_title", card.title),
                ("link_desc", card.detail),
                ("link_thumb", card.thumb),
            ] {
                if let Some(value) = value {
                    raw_meta.insert(key.into(), serde_json::Value::String(value));
                }
            }
        } else {
            let params_obj = parse_json_obj(att.params.as_deref());
            if let Some(href) = att.href.as_deref().filter(|h| !h.is_empty()) {
                raw_meta.insert("link_url".into(), serde_json::json!(href));
            }
            if let Some(title) = att
                .title
                .as_deref()
                .filter(|t| !t.is_empty() && *t != "sendBubbleMessage")
            {
                raw_meta.insert("link_title".into(), serde_json::json!(title));
            }
            if let Some(thumb) = att.thumb.as_deref().filter(|t| !t.is_empty()) {
                raw_meta.insert("link_thumb".into(), serde_json::json!(thumb));
            }
            if let Some(desc) = att.description.as_deref().filter(|d| !d.is_empty()) {
                raw_meta.insert("link_desc".into(), serde_json::json!(desc));
            }
            if let Some(sid) = att.id {
                raw_meta.insert("stickerId".into(), serde_json::json!(sid));
                if let Some(cid) = att.cat_id {
                    raw_meta.insert("cateId".into(), serde_json::json!(cid));
                }
                let st_type = att
                    .attach_type
                    .as_deref()
                    .and_then(|t| t.trim().parse::<u32>().ok())
                    .unwrap_or(7);
                raw_meta.insert("type".into(), serde_json::json!(st_type));
            }

            if att.action.as_deref() == Some("rtf") && text.trim().is_empty() {
                if let Some(t) = att.title.as_deref().filter(|s| !s.is_empty()) {
                    text = t.to_string();
                }
            }

            match m.msg_type {
                2 | 3 | 4 | 23 | 31 => {
                    raw_meta.insert("link_src".into(), serde_json::json!("Hình ảnh Zalo"));
                    if let Some(hd) = params_obj
                        .as_ref()
                        .and_then(|p| p.get("hd"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        if let Some(original) = att.href.as_deref().filter(|u| {
                            *u != hd
                                && att.thumb.as_deref().is_some_and(|thumb| {
                                    !thumb.is_empty() && thumb != *u
                                })
                                && crate::chat::is_safe_external_image_url(u)
                        }) {
                            raw_meta.insert("photo_original_url".into(), serde_json::json!(original));
                        }
                        if !raw_meta.contains_key("link_thumb") {
                            if let Some(orig) = raw_meta.get("link_url").cloned() {
                                raw_meta.insert("link_thumb".into(), orig);
                            }
                        }
                        raw_meta.insert("link_url".into(), serde_json::json!(hd));
                    }
                    if text.trim().is_empty()
                        || (text.len() > 20 && !text.contains(' ') && !text.starts_with('['))
                    {
                        text = "[Hình ảnh]".into();
                    }
                }
                6 => {
                    raw_meta.insert("link_src".into(), serde_json::json!("Thoại Zalo"));
                    if !raw_meta.contains_key("link_url") {
                        if let Some(m4a) = params_obj
                            .as_ref()
                            .and_then(|p| p.get("m4a").or_else(|| p.get("voice")))
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                        {
                            raw_meta.insert("link_url".into(), serde_json::json!(m4a));
                        }
                    }
                    if let Some(dur) = params_obj.as_ref().and_then(|p| p.get("duration")) {
                        raw_meta.insert("duration".into(), dur.clone());
                    }
                    text = "[Tin nhắn thoại]".into();
                }
                10 => {
                    text = match (att.cat_id, att.id) {
                        (Some(cid), Some(sid)) => format!("[^{cid},{sid}^]"),
                        _ => "[Nhãn dán]".into(),
                    };
                }
                12 => {
                    if text.trim().is_empty() {
                        if let Some(u) = raw_meta
                            .get("link_url")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                        {
                            text = u.to_string();
                        } else if let Some(t) = raw_meta
                            .get("link_title")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                        {
                            text = t.to_string();
                        }
                    }
                }
                18 => {
                    let loc_desc = att
                        .title
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .or_else(|| att.description.as_deref().filter(|s| !s.is_empty()))
                        .unwrap_or(text.trim());
                    if !text.trim().starts_with("[Vị trí]") {
                        text = if loc_desc.is_empty() {
                            "[Vị trí]".into()
                        } else {
                            format!("[Vị trí] {loc_desc}")
                        };
                    }
                }
                19 | 25 => {
                    raw_meta.insert("link_src".into(), serde_json::json!("Video Zalo"));
                    raw_meta.insert("link_title".into(), serde_json::json!("Video"));
                    text = "[Video]".into();
                }
                20 => {
                    if text.trim().is_empty() {
                        text = params_obj
                            .as_ref()
                            .and_then(format_highlight_msg)
                            .or_else(|| {
                                att.title
                                    .as_deref()
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                            })
                            .or_else(|| {
                                att.description
                                    .as_deref()
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                            })
                            .unwrap_or_default();
                    }
                    // System notifications should not carry link_title as a clickable card.
                    raw_meta.remove("link_title");
                }
                21 | 24 | 53 => {
                    if text.trim().is_empty() {
                        let preview = params_obj
                            .as_ref()
                            .and_then(|p| {
                                p.get("previewTxt")
                                    .and_then(|v| v.as_str())
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                                    .or_else(|| {
                                        p.get("customMsg")
                                            .and_then(|v| v.as_object())
                                            .and_then(format_highlight_msg)
                                    })
                            })
                            .or_else(|| {
                                att.title
                                    .as_deref()
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                            })
                            .or_else(|| {
                                att.description
                                    .as_deref()
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                            });
                        if let Some(p) = preview {
                            text = p;
                        }
                    }
                }
                22 => {
                    raw_meta.insert("link_src".into(), serde_json::json!("Tập tin Zalo"));
                    let title = raw_meta
                        .get("link_title")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(text.trim());
                    text = if title.is_empty() {
                        "[Tập tin]".into()
                    } else if title.starts_with("[Tập tin]") {
                        title.to_string()
                    } else {
                        format!("[Tập tin] {title}")
                    };
                }
                26 => {
                    let q = params_obj
                        .as_ref()
                        .and_then(|p| p.get("question"))
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| att.title.as_deref().filter(|s| !s.is_empty()))
                        .unwrap_or(text.trim());
                    text = if q.is_empty() {
                        "[Bình chọn]".into()
                    } else if q.starts_with("[Bình chọn]") || q.starts_with("[Khảo sát]") {
                        q.to_string()
                    } else {
                        format!("[Bình chọn] {q}")
                    };
                }
                36 => {
                    text = "[Tin nhắn đã thu hồi]".into();
                }
                _ => {}
            }
        }
    } else {
        match m.msg_type {
            3 | 4 | 31 | 2 | 23 if text.trim().is_empty() => text = "[Hình ảnh]".into(),
            6 => text = "[Tin nhắn thoại]".into(),
            10 if text.trim().is_empty() => text = "[Nhãn dán]".into(),
            19 | 25 => text = "[Video]".into(),
            22 if text.trim().is_empty() => text = "[Tập tin]".into(),
            36 => text = "[Tin nhắn đã thu hồi]".into(),
            _ => {}
        }
    }

    // Fallback URL-based video detection for non-call messages
    if msg_type_str != "chat.ecall"
        && raw_meta
            .get("link_url")
            .and_then(|v| v.as_str())
            .is_some_and(|u| {
                let l = u.to_ascii_lowercase();
                l.contains("video-") || l.contains(".dlmd.me") || l.ends_with(".mp4")
            })
    {
        msg_type_str = "chat.video.msg";
        raw_meta.insert("link_src".into(), serde_json::json!("Video Zalo"));
        raw_meta.insert("link_title".into(), serde_json::json!("Video"));
        text = "[Video]".into();
    }

    if !is_call_bubble && !matches!(msg_type_str, "chat.ecall" | "chat.contact") {
        if let Some(card) = extract_sync_v2_oa_card(
            m.msg_type,
            msg_type_str,
            &raw_content_snapshot,
            &attaches,
        ) {
            if let Ok(val) = serde_json::to_value(&card) {
                raw_meta.insert("oa_card".into(), val);
            }
            let t_trim = text.trim();
            if t_trim.is_empty() || t_trim.starts_with('[') || t_trim.starts_with('{') {
                if let Some(fallback_title) = card
                    .title
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        card.items
                            .first()
                            .map(|i| i.title.as_str())
                            .filter(|s| !s.is_empty())
                    })
                    .or_else(|| card.description.as_deref().filter(|s| !s.is_empty()))
                {
                    text = fallback_title.to_string();
                }
            }
        }
    }

    if let Some(q) = m.quote {
        let q_id = if !q.global_msg_id.is_empty() && q.global_msg_id != "0" {
            Some(q.global_msg_id)
        } else if q.cli_msg_id > 0 {
            Some(q.cli_msg_id.to_string())
        } else {
            None
        };
        if let Some(id) = q_id {
            raw_meta.insert("reply_to_id".into(), serde_json::json!(id));
        }
        if !q.from_d.is_empty() {
            raw_meta.insert("reply_to_sender".into(), serde_json::json!(q.from_d));
        }
        if let Some(clean_q) = crate::chat::normalize_quote_raw_msg(&q.msg) {
            raw_meta.insert("reply_to_text".into(), serde_json::json!(clean_q));
        }
    }

    let raw_json = if raw_meta.is_empty() {
        String::new()
    } else {
        serde_json::Value::Object(raw_meta).to_string()
    };

    crate::store::StoredMessage {
        msg_id,
        thread_id: thread_id.to_string(),
        sender_id: real_sender_id,
        sender_name,
        text,
        msg_type: msg_type_str.into(),
        ts: m.timestamp as i64,
        is_outgoing,
        raw_json,
    }
}

/// Resolve empty/missing `reply_to_text` on Sync V2 rows using target messages in the same partition or cached thread.
pub(crate) fn backfill_sync_v2_partition_quotes(
    decoded: &mut [(crate::store::StoredMessage, u64)],
    cached_thread: Option<&Thread>,
) {
    let mut id_to_text: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(th) = cached_thread {
        for m in &th.messages {
            let preview = crate::chat::quote_preview_text(m);
            let trimmed = preview.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !m.id.is_empty() && m.id != "0" {
                id_to_text.insert(m.id.clone(), preview.clone());
            }
            if !m.client_message_id.is_empty() && m.client_message_id != "0" {
                id_to_text.insert(m.client_message_id.clone(), preview.clone());
            }
        }
    }
    for (sm, cli_id) in decoded.iter() {
        let trimmed = sm.text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !sm.msg_id.is_empty() && sm.msg_id != "0" {
            id_to_text.insert(sm.msg_id.clone(), sm.text.clone());
        }
        if *cli_id > 0 {
            id_to_text.insert(cli_id.to_string(), sm.text.clone());
        }
    }
    for (sm, _) in decoded.iter_mut() {
        if !sm.raw_json.contains("reply_to_id") {
            continue;
        }
        let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&sm.raw_json) else {
            continue;
        };
        let Some(obj) = val.as_object_mut() else {
            continue;
        };
        let existing_rtext = obj.get("reply_to_text").and_then(|v| v.as_str());
        if !crate::chat::is_missing_or_raw_quote_text(existing_rtext) {
            continue;
        }
        let Some(rid) = obj
            .get("reply_to_id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty() && !s.bytes().all(|b| b == b'0'))
        else {
            continue;
        };
        if let Some(resolved) = id_to_text.get(rid) {
            obj.insert("reply_to_text".into(), serde_json::json!(resolved));
            sm.raw_json = val.to_string();
        }
    }
}

pub async fn import_sync_v2_messages(s: &Session, url: &str, _is_last: bool) -> Result<usize> {
    let owner = v2::current().context("Thiếu phiên V2.")?;
    import_sync_v2_messages_inner(s, url, &owner).await
}

#[cfg(not(feature = "history-sync-v2"))]
pub(crate) async fn import_sync_v2_messages_inner(
    _s: &Session,
    _url: &str,
    _owner: &V2Attempt,
) -> Result<usize> {
    anyhow::bail!("Bản này dùng Sync V1 và không có bộ giải mã Sync V2")
}

#[cfg(feature = "history-sync-v2")]
pub(crate) async fn import_sync_v2_messages_inner(
    s: &Session,
    url: &str,
    owner: &V2Attempt,
) -> Result<usize> {
    use crate::lifecycle_diagnostics::{Operation, Span};
    let batch = Span::begin(Operation::SyncV2Batch, None);
    let result = import_sync_v2_message_phases(s, url, owner, batch.id()).await;
    batch.finish(result.is_ok(), result.as_ref().ok().map(|&count| count as u64));
    result
}

#[cfg(feature = "history-sync-v2")]
async fn import_sync_v2_message_phases(
    s: &Session,
    url: &str,
    owner: &V2Attempt,
    parent: Option<u64>,
) -> Result<usize> {
    if !owner.live() || !s.background_allowed() {
        return Err(crate::session::BackgroundDeferred.into());
    }
    let uin = s.login.as_ref().map(|l| l.uin.clone()).unwrap_or_default();
    let sek = s.zpw_sek.clone().unwrap_or_default();
    let cookie_hdr = format!("zpw_sek={sek}; zpw_uin={uin}");

    use crate::lifecycle_diagnostics::{Operation, Span};
    let network = Span::begin(Operation::SyncV2Download, parent);
    let downloaded = async {
        let resp = s
            .http
            .get(url)
            .header("Cookie", cookie_hdr)
            .header("User-Agent", "ZaloPC-win32-26.11.12")
            .send()
            .await?;

        if !resp.status().is_success() {
            anyhow::bail!("failed to download v2 messages: HTTP {}", resp.status());
        }

        Ok::<_, anyhow::Error>(resp.bytes().await?)
    }.await;
    network.finish(downloaded.is_ok(), downloaded.as_ref().ok().map(|bytes| bytes.len() as u64));
    let bytes = downloaded?;

    let decode = Span::begin(Operation::SyncV2Decode, parent);
    let decoded = (|| {
        // wasmtime host (không cần Node.js). Multi-chunk: decrypt + unpack từng
        // chunk, nối protobuf bytes lại (đúng luồng HistoryCodec mẫu).
        let host = crate::zproto_host::ZprotoHost::load()?;
        anyhow::ensure!(owner.live(), "Đã dừng đồng bộ V2.");
        let (session_id, session_record) = owner.session.lock().ok().and_then(|v| v.clone()).context("Thiếu phiên V2.")?;
        let frames = crate::zproto_host::split_frames(&bytes)?;
        if frames.is_empty() {
            anyhow::bail!("gói sync rỗng (không có frame nào)");
        }
        let mut parts: Vec<u8> = Vec::new();
        for chunk in frames {
            let res = host.decrypt_message(&chunk, &session_record)?;
            if res.session_id != session_id {
                record(Event::SyncCorrelationMissing);
                anyhow::bail!("Gói dữ liệu không khớp phiên V2.");
            }
            if res.plaintext.is_empty() {
                anyhow::bail!("giải mã sync trả về rỗng (payload lỗi)");
            }
            let remaining = MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES.saturating_sub(parts.len());
            let unpacked = try_decompress_sync_payload_with_limit(&res.plaintext, remaining)
                .map_err(|e| anyhow::anyhow!("{e}"))?;
            if parts.len().saturating_add(unpacked.len()) > MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES {
                anyhow::bail!(
                    "tổng dung lượng payload sync vượt quá giới hạn ({} bytes)",
                    MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES
                );
            }
            parts.extend_from_slice(&unpacked);
        }
        let decrypted_bytes = parts;
        let decompressed =
            try_decompress_sync_payload_with_limit(&decrypted_bytes, MAX_SYNC_PAYLOAD_DECOMPRESSED_BYTES)
                .map_err(|e| anyhow::anyhow!("{e}"))?;

        parse_sync_chunk(&decompressed).ok_or_else(|| {
            anyhow::anyhow!(
                "payload sync hỏng ({} bytes sau giải mã, parse thất bại)",
                decompressed.len()
            )
            })
    })();
    decode.finish(decoded.is_ok(), decoded.as_ref().ok().map(|parts| parts.len() as u64));
    let partitions = decoded?;

    let persist = Span::begin(Operation::SyncV2TransformPersist, parent);
    let persist_id = persist.id();
    let persisted = (|| {
        let db_path = crate::store::db_path_for_account(&uin);
        let mut store = crate::store::MessageStore::open(&db_path)?;
        let my_name = s.login.as_ref().map(|l| l.display_name.clone()).unwrap_or_else(|| "Tôi".into());
        let mut cached_threads = crate::chat::load_threads_cache_for(&uin);

        let mut imported = 0;
        const MESSAGES_PER_TRANSACTION: usize = 256;
        for part in partitions {
            let (thread_id, is_group_hint) = map_partition(&owner.partitions, &part.id);
            let existing = cached_threads.iter().find(|t| t.id == thread_id);
            if thread_id.is_empty() || thread_id == "0"
                || existing.is_some_and(|t| is_group_hint.is_some_and(|kind| t.is_group != kind))
                || (existing.is_none() && is_group_hint.is_none())
            {
                record(Event::SyncMappingConflict);
                anyhow::bail!("Không xác định được hội thoại của phân vùng đồng bộ.");
            }
            if !thread_id.is_empty() && !cached_threads.iter().any(|t| t.id == thread_id) {
                let short: String = thread_id.chars().take(8).collect();
                cached_threads.push(Thread {
                    id: thread_id.clone(),
                    name: format!("Hội thoại {short}"),
                    is_group: is_group_hint.unwrap_or(false),
                    ..Default::default()
                });
            }
            let peer_thread_name = cached_threads
                .iter()
                .find(|t| t.id == thread_id && !t.is_group)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            let mut decoded_batch: Vec<(crate::store::StoredMessage, u64)> =
                Vec::with_capacity(part.messages.len());
            for m in part.messages {
                let cli_id = m.client_id;
                let sm = decode_sync_v2_proto_message(
                    &owner.partitions,
                    m,
                    &thread_id,
                    &uin,
                    &my_name,
                    &peer_thread_name,
                );
                decoded_batch.push((sm, cli_id));
            }
            let cached_ref = cached_threads.iter().find(|t| t.id == thread_id);
            backfill_sync_v2_partition_quotes(&mut decoded_batch, cached_ref);
            for chunk in decoded_batch.chunks(MESSAGES_PER_TRANSACTION) {
                if !owner.live() || !s.background_allowed() {
                    return Err(crate::session::BackgroundDeferred.into());
                }
                let thread = cached_ref.context("Thiếu hội thoại cho gói đồng bộ V2.")?;
                imported += owner.commit_chunk(|| {
                    store.persist_mobile_batch(thread, chunk.iter().map(|(message, _)| message), persist_id)
                })?;
            }
        }

        Ok::<_, anyhow::Error>((store, cached_threads, imported))
    })();
    persist.finish(persisted.is_ok(), persisted.as_ref().ok().map(|item| item.2 as u64));
    let (store, mut cached_threads, imported) = persisted?;
    let hydrate = Span::begin(Operation::SyncV2Hydrate, parent);
    let hydrated = store.hydrate_threads(&mut cached_threads, 50);
    hydrate.finish(hydrated.is_ok(), Some(cached_threads.len() as u64));
    hydrated?;
    if !owner.live() || !s.background_allowed() {
        return Err(crate::session::BackgroundDeferred.into());
    }
    crate::chat::save_threads_cache_for(&uin, &cached_threads);

    Ok(imported)
}

#[cfg(test)]
mod contact_card_tests {
    use super::*;

    #[test]
    fn contact_card_import_does_not_promote_attachment_id_to_sticker() {
        for action in ["recommened.user", "recommended.user", "recommened.contact"] {
            let message = ParsedProtoMsg {
                msg_type: 12,
                attaches: vec![ParsedProtoAttach {
                    action: Some(action.into()),
                    title: Some("Hà".into()),
                    description: Some("Thiết kế".into()),
                    id: Some(900),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let row = decode_sync_v2_proto_message(
                &PartitionMap::new(), message, "42", "1", "Tôi", "Bạn",
            );
            assert_eq!(row.msg_type, "chat.contact");
            assert_eq!(row.text, "[Danh thiếp] Hà");
            assert!(!row.raw_json.contains("stickerId"));
        }
    }
}

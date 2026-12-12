//! Control websocket (`zpw_ws`) — the real-time transport.
//!
//! [O] Decoded from Zalo PC 26.10.11 (`pc-dist_compact-app-pc.*.js`):
//!
//! * URL — `Q[i] + "?" + commonParams`, then the client appends `&t=<ms>`
//!   (`getSocketUrl`, `_connectSocket`). `Q` is the login-config `zpw_ws` list.
//! * Frame — 4-byte header + UTF-8 JSON: `u8 version`, `u16 LE cmd`, `u8 subCmd`
//!   (`_send`, `_getHeader`, `_processEventBlob`).
//! * The server speaks first: `cmd 1` (`AUTHEN`) with `{key, encrypt, data}`.
//!   `key` is base64 and becomes the AES-GCM key (`_cipherKey`).
//! * `encrypt`: 0 plain, 1 base64+zlib, 2 AES-GCM+zlib, 3 AES-GCM
//!   (`_decrypt`, `_decompress`). AES-GCM blob = `iv(16) | aad(16) | ciphertext||tag`.
//! * After auth the payload lists the queues to pull (`data.ctrl_qCmds`); each is pulled with
//!   `{cmd, subCmd, data:{first, reqId:"req_N", lastId, preIds}}` (`doGetOffline`).
//! * Ping — `{version:1, cmd:2, subCmd:1, data:{eventId}}`; `_onPong` matches `eventId`.
//!
//! HTTP long-polling only ever carries durable actions; live VoIP invites are socket-only,
//! which is why a polling-only callee sees `act:"answer" status:5` and never `act:"request"`.

use aes::{Aes128, Aes256};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::AesGcm;
use anyhow::{anyhow, bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{SinkExt, StreamExt};
use generic_array::typenum::U16;
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{COOKIE, ORIGIN, USER_AGENT};
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::session::{BackgroundAccess, BackgroundDeferred, Session, SessionStatus};

// -- command codes (`A={AUTHEN:1,PING:2,...,CTRL_*}` in the bundle) -------------

pub const CMD_AUTHEN: u16 = 1;
pub const CMD_PING: u16 = 2;
pub const CMD_PING_ACTIVE: u16 = 4;
pub const SUB_KEEP_CONNECTION: u8 = 1;
pub const SUB_KEEP_ACTIVE: u8 = 2;

pub const CMD_CTRL_PUSH_CTRL: u16 = 601;
pub const CMD_CTRL_ACTION: u16 = 602;
pub const CMD_CTRL_PULL_CTRL: u16 = 603;
pub const CMD_CTRL_PULL_VOIP: u16 = 604;

pub const CMD_PUSH_MSG_1_1: u16 = 501;
pub const CMD_PUSH_MSG_GROUP: u16 = 521;
pub const CMD_PULL_MSG_1_1: u16 = 510;
pub const CMD_PULL_MSG_GROUP: u16 = 511;
pub const CMD_PULL_MSG_513: u16 = 513;
pub const CMD_PULL_MSG_514: u16 = 514;
pub const CMD_PULL_MSG_515: u16 = 515;
pub const CMD_PULL_MSG_517: u16 = 517;
pub const CMD_PULL_MSG_518: u16 = 518;
pub const CMD_HAS_MSG: u16 = 533;
pub const CMD_PUSH_MISS_MSG: u16 = 534;
pub const CMD_GET_MSG: u16 = 570;
pub const CMD_SYNC_REQUEST: u16 = 590;
pub const CMD_SYNC_ACK_DELETE: u16 = 591;
pub const CMD_SYNC_MOBILE_WAKE_UP: u16 = 592;

#[derive(Default)]
struct ActiveOutbound {
    generation: u64,
    sender: Option<mpsc::Sender<Vec<u8>>>,
}

static WS_OUTBOUND: std::sync::Mutex<ActiveOutbound> =
    std::sync::Mutex::new(ActiveOutbound { generation: 0, sender: None });
static WS_ACTIVE_AUTHED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// True while the active account's socket is connected and authenticated.
pub fn is_connected() -> bool {
    WS_ACTIVE_AUTHED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pending outbound frames on the active socket, sampled without waiting on its lock.
pub(crate) fn outbound_queue_depth() -> Option<usize> {
    let slot = WS_OUTBOUND.try_lock().ok()?;
    let sender = slot.sender.as_ref()?;
    Some(sender.max_capacity().saturating_sub(sender.capacity()))
}

fn clear_active_outbound(slot: &mut ActiveOutbound) {
    slot.sender = None;
    if WS_ACTIVE_AUTHED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        crate::lifecycle_diagnostics::record(crate::lifecycle_diagnostics::Event::NetworkDisconnected);
    }
}

struct ActiveConnGuard {
    generation: u64,
    sender: mpsc::Sender<Vec<u8>>,
}

impl ActiveConnGuard {
    fn publish(&self) {
        if let Ok(mut slot) = WS_OUTBOUND.lock() {
            if slot.generation == self.generation {
                slot.sender = Some(self.sender.clone());
                WS_ACTIVE_AUTHED.store(true, std::sync::atomic::Ordering::Relaxed);
                crate::lifecycle_diagnostics::record(crate::lifecycle_diagnostics::Event::NetworkReconnected);
            }
        }
    }
}

impl Drop for ActiveConnGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = WS_OUTBOUND.lock() {
            if slot.sender.as_ref().is_some_and(|tx| tx.same_channel(&self.sender)) {
                clear_active_outbound(&mut slot);
            }
        }
    }
}

/// Queues a frame only for the authenticated active socket, returning false when full.
pub fn send_ws_frame(cmd: u16, sub_cmd: u8, version: u8, data: Option<&Value>) -> bool {
    if let Ok(guard) = WS_OUTBOUND.lock() {
        if let Some(ref tx) = guard.sender {
            if let Ok(permit) = tx.try_reserve() {
                permit.send(encode_frame(cmd, sub_cmd, version, data));
                return true;
            }
        }
    }
    false
}

/// Emit `SYNC_MESSAGE.REQUEST_MOBILE_WAKE_UP` (`cmd 592`, `subCmd 0`) over the live WebSocket
/// to wake up the user's phone Zalo client for cross-device message sync.
pub fn send_mobile_wakeup(sync_id: &str) -> bool {
    let req_id = format!("req_592_{}", now_ms());
    let body = json!({
        "reqId": req_id,
        "syncId": sync_id,
        "toDevice": 0
    });
    send_ws_frame(CMD_SYNC_MOBILE_WAKE_UP, 0, 1, Some(&body))
}

/// Emit `SYNC_MESSAGE.REQUEST` (`cmd 590`, `subCmd 0`) over the live WebSocket.
pub fn send_sync_message_ws_request(payload: &Value) -> bool {
    let req_id = format!("req_590_{}", now_ms());
    let body = json!({
        "reqId": req_id,
        "data": payload
    });
    send_ws_frame(CMD_SYNC_REQUEST, 0, 1, Some(&body))
}

/// Mã lý do giải phóng phiên Sync V2 (`cmd 591`, `app.asar` `DisposeReason` enum).
pub const SYNC_DISPOSE_USER_CANCEL: u8 = 0;
pub const SYNC_DISPOSE_SUCCESS: u8 = 1;
pub const SYNC_DISPOSE_ERROR: u8 = 2;
pub const SYNC_DISPOSE_OUTDATED: u8 = 3;

/// Emit `SYNC_MESSAGE.ACK_DELETE_SYNC_SESSION` (`cmd 591`, `subCmd 0`).
/// Zalo PC gửi khi release session (xong/huỷ/lỗi) — server/phone dọn session.
/// Lưu ý: `reason` trên wire BẮT BUỘC là số nguyên `0..=3` (`UserCancel=0`, `SyncSuccess=1`,
/// `Error=2`, `OutDated=3`), gửi chuỗi sẽ bị server từ chối khiến Zalo Mobile treo "Đang đồng bộ tin nhắn...".
pub fn send_sync_ack_delete(sync_id: &str, reason: u8) -> bool {
    let req_id = format!("req_591_{}", now_ms());
    let body = json!({
        "reqId": req_id,
        "data": {
            "syncId": sync_id,
            "toDevice": 0,
            "reason": reason,
        }
    });
    send_ws_frame(CMD_SYNC_ACK_DELETE, 0, 1, Some(&body))
}
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) ZaloPC/26.10.11 Chrome/122.0.0.0 Electron/29.0.0 Safari/537.36";

const PING_SECS: u64 = 15;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(20);
const AUTH_TIMEOUT: Duration = Duration::from_secs(20);
const WS_INBOUND_TIMEOUT: Duration = Duration::from_secs(PING_SECS * 4);
const MAX_ACTIVE_OUTBOUND: usize = 32;
static RESUME: std::sync::LazyLock<tokio::sync::watch::Sender<()>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::channel(()).0);

/// Reconnect live sockets after the desktop watchdog detects OS resume.
pub(crate) fn reconnect_after_resume() {
    RESUME.send_replace(());
}

// -- wire level ----------------------------------------------------------------

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn trace_on() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| crate::logger::sensitive_trace_enabled() && std::env::var("ZCALL_WS_TRACE").as_deref() == Ok("1"))
}

fn trace(msg: impl std::fmt::Display) {
    if trace_on() {
        eprintln!("[ws] {msg}");
    }
}

/// Encode one frame: `u8 version | u16 LE cmd | u8 subCmd | JSON body`.
pub fn encode_frame(cmd: u16, sub_cmd: u8, version: u8, data: Option<&Value>) -> Vec<u8> {
    let body = data.map(|d| d.to_string()).unwrap_or_default();
    let mut out = Vec::with_capacity(4 + body.len());
    out.push(version);
    out.extend_from_slice(&cmd.to_le_bytes());
    out.push(sub_cmd);
    out.extend_from_slice(body.as_bytes());
    out
}

/// Decode one frame into `(version, cmd, subCmd, JSON)`.
pub fn decode_frame(buf: &[u8]) -> Option<(u8, u16, u8, Value)> {
    if buf.len() < 4 {
        return None;
    }
    let version = buf[0];
    let cmd = u16::from_le_bytes([buf[1], buf[2]]);
    let sub_cmd = buf[3];
    let body = &buf[4..];
    if body.is_empty() {
        return Some((version, cmd, sub_cmd, Value::Null));
    }
    let value = serde_json::from_slice(body).ok()?;
    Some((version, cmd, sub_cmd, value))
}

/// `decodeURIComponent` for the AES branch, tolerating raw `+`/`/`/`=` base64.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Inflate a decrypted payload.
///
/// [O] The server sends **gzip** (`1f 8b 08 …`) for `encrypt` 2/3; the JS side calls a generic
/// `inflate` helper that sniffs the container. Older captures decoded zlib, so try gzip first
/// (by magic), then zlib, then raw deflate.
fn inflate(buf: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;
    if trace_on() {
        trace(format_args!("inflate input {} bytes", buf.len()));
    }
    let attempts: [(&str, fn(&[u8]) -> Box<dyn Read + '_>); 2] = [
        ("gzip", |b| Box::new(flate2::read::GzDecoder::new(b))),
        ("zlib", |b| Box::new(flate2::read::ZlibDecoder::new(b))),
    ];
    let order: [usize; 2] = if buf.starts_with(&[0x1f, 0x8b]) {
        [0, 1]
    } else {
        [1, 0]
    };
    let mut last_err: Option<anyhow::Error> = None;
    for idx in order {
        let (name, make) = attempts[idx];
        let mut out = Vec::new();
        match make(buf).read_to_end(&mut out) {
            Ok(_) if !out.is_empty() => {
                trace(format!("inflate ok via {name}: {} -> {} bytes", buf.len(), out.len()));
                return Ok(out);
            }
            Ok(_) => last_err = Some(anyhow!("{name}: empty output")),
            Err(e) => last_err = Some(anyhow!("{name}: {e}")),
        }
    }
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(buf).read_to_end(&mut out)?;
    if out.is_empty() {
        return Err(last_err.unwrap_or_else(|| anyhow!("empty inflate output")));
    }
    Ok(out)
}

/// AES-GCM with a 16-byte nonce: `iv(16) | aad(16) | ciphertext||tag(16)`.
fn gcm_decrypt(key: &[u8], blob: &[u8]) -> Result<Vec<u8>> {
    if blob.len() < 48 {
        bail!("aes-gcm blob too short ({})", blob.len());
    }
    let nonce = aes_gcm::Nonce::<U16>::from_slice(&blob[..16]);
    let payload = Payload {
        msg: &blob[32..],
        aad: &blob[16..32],
    };
    let plain = match key.len() {
        32 => AesGcm::<Aes256, U16>::new_from_slice(key)
            .map_err(|e| anyhow!("aes key: {e}"))?
            .decrypt(nonce, payload)
            .map_err(|e| anyhow!("aes-gcm: {e}"))?,
        16 => AesGcm::<Aes128, U16>::new_from_slice(key)
            .map_err(|e| anyhow!("aes key: {e}"))?
            .decrypt(nonce, payload)
            .map_err(|e| anyhow!("aes-gcm: {e}"))?,
        n => bail!("unsupported AES key length {n}"),
    };
    Ok(plain)
}

/// Apply the envelope's `encrypt` scheme to its `data` field.
pub fn decrypt_payload(cipher_key: Option<&[u8]>, encrypt: u8, data: &str) -> Result<Vec<u8>> {
    match encrypt {
        0 => Ok(data.as_bytes().to_vec()),
        1 => inflate(&B64.decode(data)?),
        2 => {
            let key = cipher_key.ok_or_else(|| anyhow!("no cipher key"))?;
            let raw = B64.decode(percent_decode(data))?;
            inflate(&gcm_decrypt(key, &raw)?)
        }
        3 => {
            let key = cipher_key.ok_or_else(|| anyhow!("no cipher key"))?;
            let raw = B64.decode(percent_decode(data))?;
            gcm_decrypt(key, &raw)
        }
        other => bail!("unsupported encrypt type {other}"),
    }
}

// -- client --------------------------------------------------------------------

/// One decrypted socket event.
#[derive(Debug, Clone)]
pub struct WsEvent {
    pub cmd: u16,
    pub sub_cmd: u8,
    pub version: u8,
    /// Decrypted body when possible, otherwise the raw envelope.
    pub payload: Value,
}

impl WsEvent {
    /// `true` for anything that may carry a VoIP invite (`601` push, `604` pull page).
    pub fn is_voip_ish(&self) -> bool {
        matches!(
            self.cmd,
            CMD_CTRL_PUSH_CTRL | CMD_CTRL_ACTION | CMD_CTRL_PULL_CTRL | CMD_CTRL_PULL_VOIP
        )
    }

    /// `true` for real-time or offline chat message frames (`501`, `521`, `510`, `511`, `515`, `570`, …).
    pub fn is_chat_ish(&self) -> bool {
        matches!(
            self.cmd,
            CMD_PUSH_MSG_1_1
                | CMD_PUSH_MSG_GROUP
                | CMD_PULL_MSG_1_1
                | CMD_PULL_MSG_GROUP
                | CMD_PULL_MSG_513
                | CMD_PULL_MSG_514
                | CMD_PULL_MSG_515
                | CMD_PULL_MSG_517
                | CMD_PULL_MSG_518
                | CMD_PUSH_MISS_MSG
                | CMD_GET_MSG
        )
    }
}

fn allowed_socket_endpoint(raw: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(raw) else { return false };
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return false;
    }
    let Some(host) = url.host_str() else { return false };
    #[cfg(test)]
    if url.scheme() == "ws" && host == "127.0.0.1" {
        return true;
    }
    url.scheme() == "wss" && (host == "zalo.me" || host.ends_with(".zalo.me")
        || host == "zaloapp.com" || host.ends_with(".zaloapp.com"))
}

fn build_url(sess: &Session, endpoint_idx: usize) -> String {
    let endpoints = &sess.domains.ws;
    let base = endpoint_idx.checked_rem(endpoints.len())
        .and_then(|index| endpoints.get(index))
        .filter(|url| allowed_socket_endpoint(url))
        .map_or("wss://ws1-msg.chat.zalo.me", String::as_str);
    // The server's `zlpws` front end answers `501 Not Implemented` to a request line with an
    // empty path (`GET ?zpw_ver=...`), so always send an explicit `/`.
    let (host, query) = match base.split_once('?') {
        Some((h, q)) => (h, Some(q)),
        None => (base, None),
    };
    // Authority-only URLs (`wss://host`) need an explicit `/` before the query string.
    let after_scheme = host.split_once("://").map(|(_, rest)| rest).unwrap_or(host);
    let has_path = after_scheme.contains('/');
    let mut url = format!("{host}{}", if has_path { "" } else { "/" });
    let extra = format!("{}&t={}", sess.common_params(), now_ms());
    url.push('?');
    if let Some(q) = query {
        url.push_str(q);
        url.push('&');
    }
    url.push_str(&extra);
    url
}

/// Queues the server told us to pull.
///
/// The auth payload lists the exact shard-local queue names (`603_1`, `610_1`, …); pulling a
/// queue the worker does not own (e.g. `604_0`) closes the socket with `3002 NOT_FOUND_WORKER`,
/// so only server-listed queues are used.
fn queues_from_auth(auth: &Value) -> Vec<(u16, u8)> {
    let mut out: Vec<(u16, u8)> = Vec::new();
    for key in ["ctrl_qCmds", "qCmds"] {
        if let Some(arr) = auth.pointer(&format!("/data/{key}")).and_then(|v| v.as_array()) {
            for q in arr {
                let cmd = q.get("cmd").and_then(|v| v.as_u64());
                let sub = q.get("subCmd").and_then(|v| v.as_u64()).unwrap_or(0);
                if let Some(cmd) = cmd {
                    let pair = (cmd as u16, sub as u8);
                    if !out.contains(&pair) {
                        out.push(pair);
                    }
                }
            }
        }
    }
    out
}

/// Extract the latest queue cursor (`lastActionId`, `queueStatus.<q>.lastId`, or max `controls[].actionId`)
/// from a decrypted WebSocket pull/push payload so reconnects do not replay old events from `lastId: 1`.
pub fn extract_queue_cursor(cmd: u16, sub_cmd: u8, payload: &Value) -> Option<Value> {
    let qkey = format!("{cmd}_{sub_cmd}");
    if let Some(v) = payload
        .pointer("/data/lastActionId")
        .or_else(|| payload.pointer(&format!("/data/queueStatus/{qkey}/lastId")))
    {
        let valid = match v {
            Value::Number(n) => n.as_i64().unwrap_or(0) > 1,
            Value::String(s) => !s.is_empty() && s != "0" && s != "1",
            _ => false,
        };
        if valid {
            return Some(v.clone());
        }
    }
    let controls = payload.pointer("/data/controls").and_then(Value::as_array)?;
    let mut best: Option<(u64, String)> = None;
    for item in controls {
        let Some(raw) = item.get("actionId") else {
            continue;
        };
        let (num, text) = match raw {
            Value::String(s) => (s.parse::<u64>().ok()?, s.clone()),
            Value::Number(n) => {
                let u = n.as_u64()?;
                (u, u.to_string())
            }
            _ => continue,
        };
        if best.as_ref().is_none_or(|(b, _)| num > *b) {
            best = Some((num, text));
        }
    }
    best.map(|(_, s)| Value::String(s))
}

/// Build an initial or resumed WebSocket queue pull frame.
///
/// Uses `first: true, lastId: 1` when no cursor has been observed yet, and resumes from
/// `cursor` (`first: false`) on subsequent reconnects so stale control events are not replayed.
pub fn pull_frame_with_cursor(
    cmd: u16,
    sub_cmd: u8,
    req_id: &str,
    cursor: Option<&Value>,
) -> Vec<u8> {
    let data = match cursor {
        Some(last_id) => json!({
            "first": false,
            "reqId": req_id,
            "lastId": last_id,
            "preIds": [],
        }),
        None => json!({
            "first": true,
            "reqId": req_id,
            "lastId": 1,
            "preIds": [],
        }),
    };
    encode_frame(cmd, sub_cmd, 1, Some(&data))
}

fn pull_next_frame(
    cmd: u16,
    sub_cmd: u8,
    req_id: &str,
    last_id: Value,
    pre_ids: Value,
) -> Vec<u8> {
    let data = json!({
        "first": false,
        "reqId": req_id,
        "lastId": last_id,
        "preIds": pre_ids,
    });
    encode_frame(cmd, sub_cmd, 1, Some(&data))
}

/// Connect, authenticate, pull the control/voip queues, then stream events.
///
/// Retries transient failures with capped backoff and observes session access decisions.
pub fn spawn(sess: Session) -> mpsc::UnboundedReceiver<WsEvent> {
    let Ok(mut slot) = WS_OUTBOUND.lock() else { return mpsc::unbounded_channel().1 };
    slot.generation = slot.generation.wrapping_add(1);
    let generation = slot.generation;
    clear_active_outbound(&mut slot);
    drop(slot);
    spawn_with_role(sess, SocketRole::Active(generation))
}

/// Like [`spawn`], for an account that is signed in but not shown in the UI.
///
/// The socket only receives: it never becomes the target of [`send_ws_frame`], so
/// outbound frames of the active account cannot leak onto another account's connection.
pub fn spawn_passive(sess: Session) -> mpsc::UnboundedReceiver<WsEvent> {
    spawn_with_role(sess, SocketRole::Passive)
}

/// Whether a socket carries the UI's outbound frames or only listens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SocketRole {
    Active(u64),
    Passive,
}

fn spawn_with_role(sess: Session, role: SocketRole) -> mpsc::UnboundedReceiver<WsEvent> {
    let (tx, rx) = mpsc::unbounded_channel();
    let mut resume = RESUME.subscribe();
    let mut background = sess.background.subscribe();
    tokio::spawn(async move {
        let mut backoff = 2u64;
        let mut endpoint_idx = 0usize;
        // Task-owned cursor table (single-writer, no lock) preserved across reconnects.
        let mut queue_cursors: std::collections::HashMap<(u16, u8), Value> =
            std::collections::HashMap::new();
        loop {
            let access = *background.borrow_and_update();
            if sess.is_expired_marked() || access.stopped() {
                // Retain the receiver until dropped. An empty channel would make callers
                // replace this task with another one using the same refused credentials.
                tx.closed().await;
                break;
            }
            let remaining = access.remaining();
            if !remaining.is_zero() {
                tokio::select! {
                    _ = tx.closed() => break,
                    _ = background.changed() => {}
                    _ = tokio::time::sleep(remaining.min(Duration::from_secs(3600))) => {}
                }
                continue;
            }
            let mut authenticated_at = None;
            tokio::select! {
                biased;
                _ = tx.closed() => break,
                _ = background.changed() => continue,
                _ = resume.changed() => {
                    backoff = 2;
                    continue;
                }
                result = run_once(&sess, &tx, endpoint_idx, role, &mut queue_cursors, &mut authenticated_at) => {
                    match result {
                        Ok(reason) => trace(format_args!("closed: {reason}")),
                        Err(_) => trace("transport ended"),
                    }
                }
            }
            if !sess.background_allowed() {
                continue;
            }
            if authenticated_at.is_some_and(|stamp: tokio::time::Instant| stamp.elapsed() >= WS_INBOUND_TIMEOUT) {
                backoff = 2;
            }
            if matches!(role, SocketRole::Active(_)) {
                crate::lifecycle_diagnostics::record(crate::lifecycle_diagnostics::Event::ReconnectScheduled);
            }
            endpoint_idx = endpoint_idx.wrapping_add(1);
            tokio::select! {
                biased;
                _ = tx.closed() => break,
                _ = background.changed() => continue,
                _ = resume.changed() => {
                    backoff = 2;
                    continue;
                }
                _ = tokio::time::sleep(Duration::from_secs(backoff)) => {}
            }
            backoff = (backoff * 2).min(30);
        }
    });
    rx
}

async fn send_with_deadline(
    ws: &mut (impl futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin),
    message: Message,
) -> Result<()> {
    tokio::time::timeout(HANDSHAKE_TIMEOUT, ws.send(message)).await??;
    Ok(())
}

async fn run_once(
    sess: &Session,
    tx: &mpsc::UnboundedSender<WsEvent>,
    endpoint_idx: usize,
    role: SocketRole,
    queue_cursors: &mut std::collections::HashMap<(u16, u8), Value>,
    authenticated_at: &mut Option<tokio::time::Instant>,
) -> Result<String> {
    let mut req = build_url(sess, endpoint_idx).into_client_request()?;
    {
        let h = req.headers_mut();
        if let Some(sek) = sess.zpw_sek.as_deref().filter(|s| !s.is_empty()) {
            h.insert(
                COOKIE,
                HeaderValue::from_str(&format!("zpw_sek={sek}; _zlang=vi"))?,
            );
            h.insert("zpw_sek", HeaderValue::from_str(sek)?);
        }
        h.insert(ORIGIN, HeaderValue::from_static("https://chat.zalo.me"));
        h.insert(USER_AGENT, HeaderValue::from_static(UA));
    }

    let (mut ws, resp) = match tokio::time::timeout(HANDSHAKE_TIMEOUT, connect_async(req)).await? {
        Ok(pair) => pair,
        Err(tokio_tungstenite::tungstenite::Error::Http(resp)) => {
            let retry_after = resp.headers().get("retry-after").and_then(|value| value.to_str().ok());
            if let Some(access) = BackgroundAccess::from_http(resp.status().as_u16(), retry_after) {
                sess.apply_background_access(access);
                return Err(BackgroundDeferred.into());
            }
            bail!("handshake status {}", resp.status());
        }
        Err(e) => return Err(e.into()),
    };
    trace(format_args!("handshake {}", resp.status()));

    let mut cipher_key: Option<Vec<u8>> = None;
    let mut authed = false;
    let mut req_id = 0u64;
    let mut ping = tokio::time::interval(Duration::from_secs(PING_SECS));
    ping.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    ping.tick().await; // consume the immediate first tick

    // Only an authenticated active socket publishes its bounded outbound sender.
    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(MAX_ACTIVE_OUTBOUND);
    let conn_guard = match role {
        SocketRole::Active(generation) => Some(ActiveConnGuard { generation, sender: out_tx.clone() }),
        SocketRole::Passive => None,
    };
    let _out_tx = out_tx;
    let auth_deadline = tokio::time::sleep(AUTH_TIMEOUT);
    let inbound_deadline = tokio::time::sleep(WS_INBOUND_TIMEOUT);
    tokio::pin!(auth_deadline, inbound_deadline);
    loop {
        tokio::select! {
            _ = &mut auth_deadline, if !authed => {
                return Ok("authentication timed out".into());
            }
            _ = &mut inbound_deadline, if authed => return Ok("inbound timed out".into()),
            _ = ping.tick() => {
                if authed {
                    let body = json!({ "eventId": now_ms() });
                    let f = encode_frame(CMD_PING, SUB_KEEP_CONNECTION, 1, Some(&body));
                    send_with_deadline(&mut ws, Message::Binary(f.into())).await?;
                    trace("-> ping");
                }
            }
            Some(frame) = out_rx.recv(), if authed => {
                send_with_deadline(&mut ws, Message::Binary(frame.into())).await?;
                trace("-> outbound ws frame");
            }
            incoming = ws.next() => {
                let Some(incoming) = incoming else {
                    return Ok("eof".into());
                };
                let incoming = incoming?;
                if authed {
                    inbound_deadline.as_mut().reset(tokio::time::Instant::now() + WS_INBOUND_TIMEOUT);
                }
                let buf = match incoming {
                    Message::Binary(b) => b,
                    Message::Text(_) => {
                        trace("<- text frame");
                        continue;
                    }
                    Message::Ping(p) => {
                        send_with_deadline(&mut ws, Message::Pong(p)).await?;
                        continue;
                    }
                    Message::Close(Some(close)) if close.code == tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Policy => {
                        sess.apply_background_access(BackgroundAccess::AccessRefused);
                        return Err(BackgroundDeferred.into());
                    }
                    Message::Close(_) => return Ok("peer closed".into()),
                    _ => continue,
                };

                let Some((version, cmd, sub_cmd, envelope)) = decode_frame(&buf) else {
                    trace(format!("<- undecodable {} bytes", buf.len()));
                    continue;
                };

                let encrypt = envelope.get("encrypt").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
                let err = envelope.get("error_code").and_then(|v| v.as_i64());
                trace(format_args!("<- v{version} cmd={cmd} sub={sub_cmd} enc={encrypt} err={err:?}"));

                if cmd == CMD_AUTHEN {
                    if let Some(key) = envelope.get("key").and_then(|v| v.as_str()) {
                        if !key.is_empty() {
                            cipher_key = Some(B64.decode(key)?);
                            trace(format!(
                                "cipher key {} bytes",
                                cipher_key.as_ref().map(|k| k.len()).unwrap_or(0)
                            ));
                        }
                    }
                    let raw = envelope.get("data").and_then(|v| v.as_str()).unwrap_or_default();
                    let plain = decrypt_payload(cipher_key.as_deref(), encrypt, raw)?;
                    let auth: Value = serde_json::from_slice(&plain)?;
                    let code = auth.get("error_code").and_then(Value::as_i64);
                    if let Some(code) = code.filter(|code| *code != 0) {
                        let access = if SessionStatus::from_error_code(code) == SessionStatus::Expired {
                            BackgroundAccess::AuthenticationRequired
                        } else {
                            BackgroundAccess::AccessRefused
                        };
                        sess.apply_background_access(access);
                        return Err(BackgroundDeferred.into());
                    }
                    if code.is_none() {
                        return Ok("missing authentication result".into());
                    }
                    if authed {
                        continue;
                    }
                    authed = true;
                    let now = tokio::time::Instant::now();
                    *authenticated_at = Some(now);
                    inbound_deadline.as_mut().reset(now + WS_INBOUND_TIMEOUT);
                    if let Some(guard) = &conn_guard { guard.publish(); }
                    let _ = tx.send(WsEvent { cmd, sub_cmd, version, payload: auth.clone() });

                    for (qcmd, qsub) in queues_from_auth(&auth) {
                        let id = format!("req_{req_id}");
                        req_id += 1;
                        let cursor = queue_cursors.get(&(qcmd, qsub));
                        send_with_deadline(&mut ws, Message::Binary(
                            pull_frame_with_cursor(qcmd, qsub, &id, cursor).into(),
                        ))
                        .await?;
                        trace(format!("-> pull {qcmd}_{qsub} {id}"));
                    }
                    continue;
                }
                if !authed {
                    continue;
                }

                let payload = if encrypt == 0 {
                    envelope.clone()
                } else {
                    match envelope.get("data").and_then(|v| v.as_str()) {
                        Some(d) => decrypt_payload(cipher_key.as_deref(), encrypt, d)
                            .ok()
                            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                            .unwrap_or_else(|| envelope.clone()),
                        None => envelope.clone(),
                    }
                };
                if let Some(cursor) = extract_queue_cursor(cmd, sub_cmd, &payload) {
                    queue_cursors.insert((cmd, sub_cmd), cursor);
                }
                if cmd == CMD_HAS_MSG {
                    if let (Some(qid), Some(ids)) = (
                        payload.pointer("/data/queueId").cloned(),
                        payload.pointer("/data/ids").cloned(),
                    ) {
                        let id = format!("req_{req_id}");
                        req_id += 1;
                        let get_req = json!({
                            "queueId": qid,
                            "ids": ids,
                            "lastId": "1",
                            "reqId": id,
                        });
                        send_with_deadline(&mut ws, Message::Binary(
                            encode_frame(CMD_GET_MSG, 0, 1, Some(&get_req)).into(),
                        )).await?;
                        trace(format!("-> get_msg 570_0 {id}"));
                    }
                }
                if payload.pointer("/data/more").and_then(|v| v.as_i64()) == Some(1) {
                    let qkey = format!("{cmd}_{sub_cmd}");
                    let last_id = payload
                        .pointer("/data/lastActionId")
                        .or_else(|| payload.pointer(&format!("/data/queueStatus/{qkey}/lastId")))
                        .cloned()
                        .unwrap_or(json!(1));
                    let pre_ids = payload
                        .pointer(&format!("/data/queueStatus/{qkey}/ids"))
                        .cloned()
                        .unwrap_or_else(|| json!([]));
                    let id = format!("req_{req_id}");
                    req_id += 1;
                    send_with_deadline(&mut ws, Message::Binary(
                        pull_next_frame(cmd, sub_cmd, &id, last_id, pre_ids).into(),
                    )).await?;
                    trace(format!("-> pull next {qkey} {id}"));
                }
                if tx.send(WsEvent { cmd, sub_cmd, version, payload }).is_err() {
                    return Ok("receiver dropped".into());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::time::timeout;

    const DEADLINE: Duration = Duration::from_secs(5);

    fn local_session(listener: &TcpListener) -> Session {
        let mut session = Session::new(false, false, false).unwrap();
        session.domains.ws = vec![format!("ws://{}", listener.local_addr().unwrap())];
        session
    }

    #[test]
    fn allowed_hosts_require_tls_and_a_service_domain_boundary() {
        assert!(allowed_socket_endpoint("wss://ws1-msg.chat.zalo.me/"));
        assert!(allowed_socket_endpoint("wss://ws2.zaloapp.com/"));
        for url in [
            "ws://ws1-msg.chat.zalo.me/",
            "wss://ws1-msg.chat.zalo.me.example.org/",
            "wss://evilzalo.me/",
            "wss://fake@zalo.me/",
            "wss://zalo.me/#fragment",
        ] {
            assert!(!allowed_socket_endpoint(url), "{url}");
        }
    }

    async fn expect_handshake_policy(status: &str, headers: &str) -> BackgroundAccess {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let session = local_session(&listener);
        let mut policy = session.background.subscribe();
        let receiver = spawn_passive(session);
        let (mut stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
        let mut request = [0; 4096];
        assert!(stream.read(&mut request).await.unwrap() > 0);
        stream
            .write_all(format!("HTTP/1.1 {status}\r\n{headers}Content-Length: 0\r\n\r\n").as_bytes())
            .await
            .unwrap();
        timeout(DEADLINE, policy.changed()).await.unwrap().unwrap();
        reconnect_after_resume();
        assert!(timeout(Duration::from_millis(150), listener.accept()).await.is_err());
        drop(receiver);
        let value = *policy.borrow_and_update();
        value
    }

    #[tokio::test]
    async fn reconnect_uses_saved_cursor_and_respects_denial_and_cooldown() {
        assert_eq!(expect_handshake_policy("401 Unauthorized", "").await, BackgroundAccess::AuthenticationRequired);
        assert_eq!(expect_handshake_policy("403 Forbidden", "").await, BackgroundAccess::AccessRefused);
        let pause = expect_handshake_policy("429 Too Many Requests", "Retry-After: 120\r\n").await;
        assert!(pause.remaining() > Duration::from_secs(115));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let session = local_session(&listener);
        let mut policy = session.background.subscribe();
        let mut events = spawn(session);
        let (stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
        let mut ws = timeout(DEADLINE, tokio_tungstenite::accept_async(stream)).await.unwrap().unwrap();
        assert!(!send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));
        let auth = json!({"data": json!({"error_code":0,"data":{"ctrl_qCmds":[{"cmd":603,"subCmd":1}]}}).to_string()});
        let auth_frame = encode_frame(CMD_AUTHEN, 0, 1, Some(&auth));
        for _ in 0..2 {
            ws.send(Message::Binary(auth_frame.clone().into())).await.unwrap();
        }
        let first = timeout(DEADLINE, ws.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(decode_frame(&first.into_data()).unwrap().3["first"], true);
        assert!(timeout(Duration::from_millis(100), ws.next()).await.is_err());
        let cursor = json!({"data":{"lastActionId":"42"}});
        ws.send(Message::Binary(encode_frame(CMD_CTRL_PULL_CTRL, 1, 1, Some(&cursor)).into())).await.unwrap();
        assert_eq!(timeout(DEADLINE, events.recv()).await.unwrap().unwrap().cmd, CMD_AUTHEN);
        assert_eq!(timeout(DEADLINE, events.recv()).await.unwrap().unwrap().cmd, CMD_CTRL_PULL_CTRL);

        reconnect_after_resume();
        let (stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
        let mut ws = timeout(DEADLINE, tokio_tungstenite::accept_async(stream)).await.unwrap().unwrap();
        ws.send(Message::Binary(auth_frame.into())).await.unwrap();
        let next = timeout(DEADLINE, ws.next()).await.unwrap().unwrap().unwrap();
        let body = decode_frame(&next.into_data()).unwrap().3;
        assert_eq!(body["first"], false);
        assert_eq!(body["lastId"], "42");

        let refused = json!({"data": "{\"error_code\":600}"});
        ws.send(Message::Binary(encode_frame(CMD_AUTHEN, 0, 1, Some(&refused)).into())).await.unwrap();
        timeout(DEADLINE, policy.changed()).await.unwrap().unwrap();
        assert_eq!(*policy.borrow(), BackgroundAccess::AuthenticationRequired);
        reconnect_after_resume();
        assert!(timeout(Duration::from_millis(150), listener.accept()).await.is_err());
        assert!(!send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));
    }
}

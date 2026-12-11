pub mod lifecycle_diagnostics;
pub mod performance;
pub mod branding;
pub mod account_manager;
/// Application passcode lock config, PBKDF2-HMAC-SHA256 verification, and sleep/idle policy.
pub mod app_lock;
pub mod audio;
#[cfg(feature = "full")]
pub mod background_accounts;
/// Compatibility helpers for Zalo Desktop backup files.
pub mod backup;
/// Temporary local recovery of an authorized Desktop backup key.
pub mod backup_recovery;
pub mod call;
pub mod chat;
pub mod clock;
mod codec_process;
pub mod crypto;
#[cfg(feature = "full")]
pub mod doc_preview;
pub mod endpoints;
pub mod feed;
pub mod gui;
pub mod history_sync;
/// Location parsing, Web Mercator tile math, stitching, and cookieless tile fetching.
pub mod location;
pub mod logger;
pub mod login;
pub mod media;
pub mod message_model;
/// Exact quoted-message references in loaded conversations.
pub mod message_navigation;
pub mod param_cipher;
/// Group poll detail, vote state and request params.
pub mod poll;
pub mod qr;
pub mod reactions;
pub mod session;
/// Machine- and OS-user-bound encrypted envelope storage for session credentials.
pub mod session_vault;
/// One GUI process per data folder: instance lock and "show window" requests.
pub mod single_instance;
pub mod socket;
pub mod storage_manager;
pub mod store;
#[cfg(feature = "full")]
pub mod group_llm;
#[cfg(feature = "full")]
pub mod group_stats;
#[cfg(feature = "full")]
pub mod group_watch;
#[cfg(feature = "full")]
pub mod tui;
#[cfg(feature = "full")]
pub mod ui;
pub mod unread;
pub mod voip_log;
#[cfg(feature = "history-sync-v2")]
pub mod zproto_host;

/// Writable storage selection and private atomic session writes.
pub mod data_dir;
/// Bounded media downloads, cache isolation, and resource admission.
pub mod media_resources;
/// High-ratio Zstd memory compression and bounded cache eviction helpers.
pub mod mem_compact;
/// Bounded release downloads and transactional installation.
#[cfg(feature = "full")]
pub mod updater;
/// Scheduled message queue backed by SQLite (#38, #24).
#[cfg(feature = "full")]
pub mod scheduler;
/// Local HTTP REST API, MCP JSON-RPC 2.0 server, and auto-reply rules (#35).
#[cfg(feature = "full")]
pub mod agent;
#[cfg(feature = "full")]
pub mod api_mcp;
#[cfg(feature = "full")]
pub mod auth;
#[cfg(feature = "full")]
pub mod llm;
/// Fire-and-forget OS desktop banners + notification sound for chat events.
/// Shared backend for chat/message/reaction banners
/// (DailyNotifier is intentionally NOT used: its payload is hardcoded generic).
pub mod os_notify;
#[cfg(feature = "full")]
pub mod thread_script;
#[cfg(feature = "full")]
pub mod tg_bridge;

/// Native notification authorization without delivery.
pub mod native_notifications;

#[cfg(any(windows, test))]
mod clipboard_dib;

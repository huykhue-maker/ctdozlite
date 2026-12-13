//! Display identity for the Lite edition. Storage and IPC use their existing identifiers.

#[cfg(feature = "lite")]
pub const NAME: &str = "Nhevio";
#[cfg(not(feature = "lite"))]
pub const NAME: &str = "ctdozlite";

#[cfg(feature = "lite")]
pub const VERSION: &str = "0.1.7-rc.10-preview.3";
#[cfg(not(feature = "lite"))]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(feature = "lite")]
pub(crate) const MESSAGE_NOTIFICATION_TITLE: &str = "Nhevio — Tin nhắn mới";
#[cfg(not(feature = "lite"))]
pub(crate) const MESSAGE_NOTIFICATION_TITLE: &str = "ctdozlite — Tin nhắn mới";

pub(crate) fn window_title(unread: usize) -> String {
    if unread == 0 {
        NAME.to_owned()
    } else {
        format!("({unread}) {NAME}")
    }
}

#[cfg(test)]
#[test]
fn unread_badge_and_notifications_keep_the_edition_name() {
    assert_eq!(window_title(0), NAME);
    assert_eq!(window_title(12), format!("(12) {NAME}"));
    assert!(MESSAGE_NOTIFICATION_TITLE.starts_with(NAME));
}

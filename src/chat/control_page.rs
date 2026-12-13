//! Both cursor updates and event dispatch must inspect the same envelope.

use crate::lifecycle_diagnostics::{record, Event};
use serde_json::Value;

/// Select the control page without descending into an individual action's data.
/// Reject ambiguous pages before acknowledging either queue.
pub(super) fn envelope(root: &Value) -> Option<&Value> {
    let mut node = root;
    for _ in 0..2 {
        if node.get("act").is_some() || node.get("content").is_some() {
            break;
        }
        let Some(inner) = node.get("data").filter(|d| d.is_object() || d.is_array()) else {
            break;
        };
        if node.get("controls").is_some() {
            if inner.get("controls").is_some() || inner.pointer("/data/controls").is_some() {
                return held();
            }
            break;
        }
        node = inner;
    }
    if node.pointer("/data/controls").is_some() && node.get("act").is_none() {
        return held();
    }
    Some(node)
}

pub(crate) fn page(root: &Value) -> Option<&Value> {
    let node = envelope(root)?;
    if let Some(items) = node.get("controls") {
        let Some(items) = items.as_array() else {
            return held();
        };
        if !items.iter().all(valid_item) {
            return held();
        }
    } else if let Some(items) = node.as_array() {
        for item in items {
            if let Some(controls) = item.get("controls") {
                if !controls
                    .as_array()
                    .is_some_and(|v| v.iter().all(valid_item))
                {
                    return held();
                }
            } else if !valid_item(item) {
                return held();
            }
        }
    } else if !valid_item(node) {
        return held();
    }
    Some(node)
}

fn held() -> Option<&'static Value> {
    record(Event::SyncCursorHeld);
    None
}

fn valid_item(item: &Value) -> bool {
    let action = item.get("content").unwrap_or(item);
    if !matches!(
        action.get("act_type").and_then(Value::as_str),
        Some("transfer_msg" | "syncmsgmb" | "transfer_sync2")
    ) {
        return true;
    }
    if !matches!(
        action.get("act").and_then(Value::as_str),
        Some(
            "transfer_after_login"
                | "user_confirm"
                | "transfer_status"
                | "upload_batch"
                | "transfer_error"
                | "syncmsg_info"
        )
    ) {
        return true;
    }
    let controls = super::parse_mobile_controls(item);
    if controls.iter().any(|control| control.v2_id() == Some("")) {
        record(Event::SyncCorrelationMissing);
        return false;
    }
    !controls.is_empty()
}

/// Cursor metadata can live alongside the outer data envelope.
pub(crate) fn field<'a>(root: &'a Value, inner: &'a Value, name: &str) -> Option<&'a Value> {
    inner
        .get(name)
        .or_else(|| root.get("data")?.get(name))
        .or_else(|| root.get(name))
}

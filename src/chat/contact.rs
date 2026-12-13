//! A contact is a display card, never an inferred recipient or an arbitrary link.
use super::ChatMessage;
use crate::message_model::MessageKind;
use serde_json::Value;

pub(crate) fn is_contact_action(action: &str) -> bool {
    matches!(
        action,
        "recommened.user"
            | "recommended.user"
            | "recommened.contact"
            | "recommened.vip"
            | "recommended.vip"
    )
}

pub(crate) struct Card {
    pub title: Option<String>,
    pub detail: Option<String>,
    pub thumb: Option<String>,
}

fn label(raw: &str, limit: usize) -> Option<String> {
    let text = raw.trim().trim_start_matches("[Danh thiếp]").trim();
    if text.is_empty()
        || text.starts_with(['{', '['])
        || text.starts_with("http://")
        || text.starts_with("https://")
        || text == "sendBubbleMessage"
    {
        return None;
    }
    let mut chars = text.chars().filter(|c| !c.is_control());
    let mut out: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    (!out.is_empty()).then_some(out)
}

impl Card {
    pub fn parse(kind: &str, raw: Option<&Value>) -> Option<Self> {
        let explicit = matches!(kind, "chat.contact" | "contact" | "6");
        if !explicit && kind != "chat.recommended" {
            return None;
        }
        let parsed = raw
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| s.starts_with('{') && s.len() <= 65536)
            .and_then(|s| serde_json::from_str::<Value>(s).ok());
        let body = parsed.as_ref().or(raw).unwrap_or(&Value::Null);
        let field = |key: &str| body.get(key).and_then(Value::as_str);
        let action = field("action").unwrap_or("").trim();
        if !(is_contact_action(action) || (explicit && action.is_empty())) {
            return None;
        }
        Some(Self::from_fields(
            field("title").or_else(|| body.as_str()),
            field("description"),
            field("thumb"),
        ))
    }

    pub fn from_fields(name: Option<&str>, desc: Option<&str>, image: Option<&str>) -> Self {
        let title = name.and_then(|s| label(s, 256));
        let detail = desc
            .and_then(|s| label(s, 512))
            .filter(|s| Some(s) != title.as_ref());
        let thumb = image
            .map(str::trim)
            .filter(|s| s.len() <= 2048 && s.starts_with("https://"))
            .map(str::to_owned);
        Self {
            title,
            detail,
            thumb,
        }
    }

    pub fn summary(&self) -> String {
        self.title
            .as_ref()
            .or(self.detail.as_ref())
            .map_or_else(|| "[Danh thiếp]".into(), |s| format!("[Danh thiếp] {s}"))
    }
}

impl ChatMessage {
    pub(crate) fn merge_contact(&mut self, incoming: &Self) -> bool {
        if incoming.kind != MessageKind::Contact
            || !self.allows_media_restore()
            || super::is_location_tombstone_text(&self.text)
            || self.text.starts_with("[Đã thu hồi]")
        {
            return false;
        }
        let mut changed = false;
        if self.kind != MessageKind::Contact {
            self.kind = MessageKind::Contact;
            self.text.clone_from(&incoming.text);
            self.link_url = None;
            self.link_src = None;
            self.link_title = None;
            self.link_desc = None;
            self.link_thumb = None;
            self.oa_card = None;
            self.location = None;
            self.sticker_id = None;
            changed = true;
        }
        if self.link_title.is_none() && incoming.link_title.is_some() {
            self.link_title.clone_from(&incoming.link_title);
            self.text.clone_from(&incoming.text);
            changed = true;
        }
        if self.link_desc.is_none() && incoming.link_desc.is_some() {
            self.link_desc.clone_from(&incoming.link_desc);
            if self.text == "[Danh thiếp]" {
                self.text.clone_from(&incoming.text);
            }
            changed = true;
        }
        if self.link_thumb.is_none() && incoming.link_thumb.is_some() {
            self.link_thumb.clone_from(&incoming.link_thumb);
            changed = true;
        }
        changed
    }
}

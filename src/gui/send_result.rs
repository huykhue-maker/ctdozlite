//! Route asynchronous failures without writing into another conversation.
use super::{ChatMessage, GuiEvent};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Recovery {
    Composer,
    BackgroundDraft,
    Skip,
}

pub(super) fn current(logged_in: bool, epoch: u64, active: u64) -> bool {
    logged_in && epoch == active
}

pub(super) fn recovery(
    destination: &str,
    selected: Option<&str>,
    composer_busy: bool,
    has_draft: bool,
) -> Recovery {
    if destination.is_empty() {
        return Recovery::Skip;
    }
    if selected == Some(destination) {
        if composer_busy {
            Recovery::Skip
        } else {
            Recovery::Composer
        }
    } else if has_draft {
        Recovery::Skip
    } else {
        Recovery::BackgroundDraft
    }
}

pub(super) fn sticker_upload(
    result: anyhow::Result<(serde_json::Value, ChatMessage)>,
    epoch: u64,
    thread_id: String,
    sticker_id: u64,
    cate_id: u64,
    sticker_type: u32,
) -> GuiEvent {
    match result {
        Ok((response, sent)) if super::worker::resp_error_code(&response).is_none() => {
            GuiEvent::StickerSent {
                epoch,
                thread_id,
                client_message_id: sent.client_message_id,
                msg_id: sent.id,
                sticker_id,
                cate_id,
                sticker_type,
            }
        }
        _ => GuiEvent::SendFailed {
            epoch,
            thread_id,
            text: String::new(),
            error: "Không tải được nhãn dán.".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn failed_text_stays_with_its_owner_and_never_replaces_new_work() {
        assert!(current(true, 4, 4));
        assert!(!current(false, 4, 4));
        assert!(!current(true, 4, 5));
        assert_eq!(recovery("a", Some("a"), false, false), Recovery::Composer);
        assert_eq!(recovery("a", Some("a"), true, false), Recovery::Skip);
        assert_eq!(
            recovery("a", Some("b"), false, false),
            Recovery::BackgroundDraft
        );
        assert_eq!(recovery("a", Some("b"), false, true), Recovery::Skip);
        assert_eq!(recovery("", None, false, false), Recovery::Skip);
    }

    #[test]
    fn sticker_failure_cannot_fabricate_an_outgoing_message() {
        for result in [
            Err(anyhow::anyhow!("PRIVATE_RESPONSE")),
            Ok((json!({"error_code":"-2"}), ChatMessage::default())),
        ] {
            let GuiEvent::SendFailed {
                epoch,
                thread_id,
                text,
                error,
            } = sticker_upload(result, 9, "a".into(), 7, 8, 1)
            else {
                panic!("expected a failure, not a receipt");
            };
            assert_eq!(epoch, 9);
            assert_eq!(thread_id, "a");
            assert!(text.is_empty() && !error.contains("PRIVATE_RESPONSE"));
        }
        let sent = ChatMessage {
            id: "42".into(),
            client_message_id: "15".into(),
            ..Default::default()
        };
        assert!(matches!(
            sticker_upload(Ok((json!({"error_code":0}),sent)), 9,"a".into(),7,8,1),
            GuiEvent::StickerSent {epoch:9, client_message_id, msg_id, sticker_id:7, ..}
                if client_message_id=="15" && msg_id=="42"
        ));
    }
}

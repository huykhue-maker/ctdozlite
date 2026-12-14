//! Synthetic contact envelopes, ordinary links and offline SQLite replay.
use serde_json::{json, Value};
use zalo_rust::{
    chat::{merge_group_history, ChatMessage, Thread},
    message_model::MessageKind,
    store::{persist_threads, MessageStore, StoredMessage},
};

fn received(kind: Value, content: Value) -> ChatMessage {
    let mut thread = Thread {
        id: "42".into(),
        is_group: true,
        ..Default::default()
    };
    let item = json!({"msgType":kind,"content":content,"msgId":"112","uidFrom":"87",
        "idTo":"42","dName":"Người gửi","ts":1700000000123_i64});
    let envelope = json!({"data":{"data":{"groupMsgs":[item]}}});
    merge_group_history(&mut thread, &envelope);
    merge_group_history(&mut thread, &envelope);
    assert_eq!(thread.messages.len(), 1);
    thread.messages.pop().unwrap()
}

fn offline(messages: Vec<ChatMessage>) -> Vec<ChatMessage> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("fixture.db");
    let path = file.to_str().unwrap();
    let thread = Thread {
        id: "42".into(),
        name: "Nhóm thử".into(),
        is_group: true,
        messages,
        ..Default::default()
    };
    let mut store = MessageStore::open(path).unwrap();
    for _ in 0..2 {
        persist_threads(&mut store, std::slice::from_ref(&thread)).unwrap();
    }
    assert_eq!(store.count_messages("42").unwrap(), thread.messages.len());
    drop(store);
    let store = MessageStore::open(path).unwrap();
    let mut restored = vec![];
    store.hydrate_threads(&mut restored, 50).unwrap();
    store.hydrate_threads(&mut restored, 50).unwrap();
    restored.remove(0).messages
}

#[test]
fn contacts_are_not_links_photos_or_plain_text() {
    let card = json!({"action":"recommened.user", "title":"  An Nhiên ", "description":"Nhóm thiết kế",
        "params":"OPAQUE_SENTINEL", "thumb":"https://example.invalid/avatar.jpg"});
    for kind in [
        json!("chat.contact"),
        json!("contact"),
        json!(6),
        json!("6"),
        json!("chat.recommended"),
    ] {
        for data in [card.clone(), json!(card.to_string())] {
            let msg = received(kind.clone(), data);
            assert_eq!(msg.kind, MessageKind::Contact);
            assert_eq!(msg.text, "[Danh thiếp] An Nhiên");
            assert_eq!(msg.link_title.as_deref(), Some("An Nhiên"));
            assert_eq!(msg.link_desc.as_deref(), Some("Nhóm thiết kế"));
            assert!(msg.link_url.is_none());
            let restored = offline(vec![msg]);
            assert_eq!(restored[0].kind, MessageKind::Contact);
            assert_eq!(restored[0].link_desc.as_deref(), Some("Nhóm thiết kế"));
            assert!(!restored[0].text.contains("SENTINEL"));
        }
    }
}

#[test]
fn no_url_is_required_and_untrusted_params_are_not_displayed() {
    let msg = received(
        json!("chat.recommended"),
        json!({"action":"recommended.user","title":"Vy"}),
    );
    assert_eq!(msg.text, "[Danh thiếp] Vy");
    let msg = received(
        json!("chat.contact"),
        json!({"title":42,"params":{"name":"PRIVATE"}}),
    );
    assert_eq!(msg.text, "[Danh thiếp]");
    let malformed = received(json!("chat.contact"), json!("{broken:PRIVATE"));
    assert_eq!(malformed.text, "[Danh thiếp]");
    let link = received(
        json!("chat.recommended"),
        json!({"action":"recommened.link","title":"Test","href":"https://example.invalid/"}),
    );
    assert_eq!(link.kind, MessageKind::Link);
    let call = received(
        json!(6),
        json!({"action":"recommened.misscall","title":"Cuộc gọi"}),
    );
    assert_ne!(call.kind, MessageKind::Contact);
}

#[test]
fn persisted_type_is_not_downgraded_to_text() {
    let msg = ChatMessage {
        kind: MessageKind::Contact,
        id: "111".into(),
        text: "[Danh thiếp] Nam".into(),
        ..Default::default()
    };
    assert_eq!(StoredMessage::from(&msg).msg_type, "chat.contact");
}

#[test]
fn distinct_same_second_messages_survive_reopen() {
    let msg = received(json!("chat.text"), json!("Vâng"));
    let second = ChatMessage {
        id: "113".into(),
        ..msg.clone()
    };
    let restored = offline(vec![msg, second]);
    assert_eq!(restored.len(), 2);
}

#[test]
fn live_types_keep_their_identity_after_snapshot() {
    for kind in [
        MessageKind::Location,
        MessageKind::Photo,
        MessageKind::File,
        MessageKind::Voice,
        MessageKind::Video,
        MessageKind::System,
        MessageKind::Link,
        MessageKind::Gif,
    ] {
        let msg = ChatMessage {
            kind,
            id: "111".into(),
            text: "Nội dung thử".into(),
            ts: 1700000000123,
            ..Default::default()
        };
        assert_eq!(offline(vec![msg])[0].kind, kind);
    }
}

#[test]
fn stale_snapshots_cannot_repopulate_expired_or_recalled_attachments() {
    for (text, outgoing) in [
        ("[Tin nhắn đã thu hồi]", true),
        ("[Đã thu hồi] PRIVATE_NAME", true),
        ("[Tin nhắn đã bị xóa]", false),
        (zalo_rust::chat::VANISH_EXPIRED_TEXT, false),
    ] {
        for kind in [MessageKind::Contact, MessageKind::Photo] {
            let mut store = MessageStore::open(":memory:").unwrap();
            let mut thread = Thread {
                id: "42".into(),
                is_group: true,
                messages: vec![ChatMessage {
                    id: "51".into(),
                    is_outgoing: outgoing,
                    kind,
                    text: "Nội dung cũ".into(),
                    link_title: Some("PRIVATE_NAME".into()),
                    link_thumb: Some("https://example.invalid/old.jpg".into()),
                    link_url: (kind == MessageKind::Photo)
                        .then(|| "https://example.invalid/full.jpg".into()),
                    ts: 1700000000123,
                    ..Default::default()
                }],
                ..Default::default()
            };
            persist_threads(&mut store, std::slice::from_ref(&thread)).unwrap();
            thread.messages[0] = ChatMessage {
                id: "51".into(),
                text: text.into(),
                kind: MessageKind::Text,
                is_outgoing: outgoing,
                ts: 1700000000123,
                ..Default::default()
            };
            store.hydrate_single_thread(&mut thread, 10).unwrap();
            assert_eq!(thread.messages.len(), 1);
            let msg = &thread.messages[0];
            assert_eq!(
                msg.text,
                if outgoing {
                    "[Tin nhắn đã thu hồi]"
                } else {
                    text
                }
            );
            assert_eq!(msg.kind, MessageKind::Text);
            assert!(msg.link_title.is_none() && msg.link_url.is_none() && msg.link_thumb.is_none());
        }
    }
}

#[test]
fn cold_deleted_rows_ignore_stale_video_and_card_fields() {
    let mut store = MessageStore::open(":memory:").unwrap();
    for kind in ["chat.contact", "chat.video"] {
        store
            .upsert_message(&StoredMessage {
                thread_id: "42".into(),
                msg_id: kind.into(),
                text: "[Tin nhắn đã bị xóa]".into(),
                ts: 1700000000123,
                msg_type: kind.into(),
                raw_json: json!({"link_url":"https://example.invalid/private.mp4",
                "link_title":"PRIVATE_NAME","link_thumb":"https://example.invalid/old.jpg"})
                .to_string(),
                sender_id: "87".into(),
                sender_name: "Test".into(),
                is_outgoing: false,
            })
            .unwrap();
    }
    let mut thread = Thread {
        id: "42".into(),
        ..Default::default()
    };
    store.hydrate_single_thread(&mut thread, 10).unwrap();
    assert_eq!(thread.messages.len(), 2);
    for msg in thread.messages {
        assert_eq!(msg.text, "[Tin nhắn đã bị xóa]");
        assert_eq!(msg.kind, MessageKind::Text);
        assert!(msg.link_title.is_none() && msg.link_url.is_none() && msg.link_thumb.is_none());
    }
}

#[test]
fn album_positions_and_sizes_survive_repeated_sqlite_reload() {
    let photos = (0..2)
        .map(|index| {
            let mut photo = received(
                json!("chat.photo"),
                json!({
                    "href":format!("https://example.invalid/photo-{index}.jpg"),
                    "params":{"is_group_layout":1,"group_layout_id":"album-1","id_in_group":index,
                        "total_item_in_group":2,"width":"640","height":480}
                }),
            );
            photo.id = format!("11{index}");
            photo
        })
        .collect();
    let restored = offline(photos);
    assert_eq!(restored.len(), 2);
    // Equal timestamps have no SQLite tie-breaker. The grid uses layout.index.
    for index in 0..2 {
        let photo = restored
            .iter()
            .find(|m| m.id == format!("11{index}"))
            .unwrap();
        assert_eq!(photo.kind, MessageKind::Photo);
        assert_eq!(photo.media_size, Some([640, 480]));
        let layout = photo.media_group.as_ref().unwrap();
        assert_eq!(layout.id, "album-1");
        assert_eq!((layout.index, layout.total), (index, 2));
    }
}

#[test]
fn oversized_album_fields_do_not_wrap_to_plausible_positions() {
    use zalo_rust::chat::MediaGroupLayout;
    for (index, total) in [(4294967297u64, 2u64), (1, 4294967298)] {
        let body = json!({"params":{"is_group_layout":1,"group_layout_id":"album-1",
            "id_in_group":index,"total_item_in_group":total}});
        assert!(MediaGroupLayout::from_content(&body).is_none());
    }
}

#[test]
fn replayed_media_cannot_reopen_a_hidden_message_in_any_merge_path() {
    use zalo_rust::chat::{merge_previews, merge_thread_into, VANISH_EXPIRED_TEXT};
    let mut revived = vec![];
    for (text, outgoing) in [
        (VANISH_EXPIRED_TEXT, false),
        ("[Tin nhắn đã bị xóa]", false),
        ("[Tin nhắn đã tự xóa]", false),
        ("[Tin nhắn đã thu hồi]", true),
    ] {
        let photo = json!({"msgType":"chat.photo","msgId":"112","uidFrom":if outgoing {"0"} else {"87"},
        "idTo":"42","dName":"Người gửi","ts":1700000000123_i64,
        "content":{"href":"https://example.invalid/old.jpg","thumb":"https://example.invalid/old-thumb.jpg"}});
        let envelope = json!({"data":{"groupMsgs":[photo]}});
        let mut source = Thread {
            id: "42".into(),
            is_group: true,
            ..Default::default()
        };
        merge_group_history(&mut source, &envelope);
        assert_eq!(source.messages.len(), 1);
        assert!(source.messages[0].link_url.is_some());
        let mut previews = vec![];
        merge_previews(&mut previews, &envelope);
        assert_eq!(previews.len(), 1);
        assert!(previews[0].messages[0].link_url.is_some());
        assert_eq!(source.messages[0].is_outgoing, outgoing);
        for path in ["thread", "history", "preview"] {
            let mut target = if path == "preview" {
                previews[0].clone()
            } else {
                source.clone()
            };
            target.messages[0] = ChatMessage {
                id: "112".into(),
                text: text.into(),
                kind: MessageKind::Text,
                is_outgoing: outgoing,
                ts: 1700000000123,
                ..Default::default()
            };
            match path {
                "thread" => merge_thread_into(&mut target, source.clone(), true),
                "history" => merge_group_history(&mut target, &envelope),
                _ => {
                    let mut threads = vec![target];
                    merge_previews(&mut threads, &envelope);
                    assert_eq!(threads.len(), 1);
                    target = threads.remove(0);
                }
            }
            assert_eq!(target.messages.len(), 1, "{path}: {text}");
            let msg = &target.messages[0];
            if msg.kind != MessageKind::Text
                || msg.text != text
                || msg.link_url.is_some()
                || msg.link_thumb.is_some()
            {
                revived.push((text, path));
            }
        }
    }
    assert!(revived.is_empty(), "{revived:?}");
}

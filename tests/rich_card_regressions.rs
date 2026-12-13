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

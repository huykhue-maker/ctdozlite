use zalo_rust::{
    chat::Thread,
    history_sync as sync,
    store::{persist_received_messages, MessageStore, StoredMessage, StoredThread},
};

#[test]
fn ambiguous_mapping_does_not_change_conversation_kind() {
    sync::record_sync_v2_partition_map(&[
        ("x".into(), "one".into(), false),
        ("x".into(), "two".into(), true),
        ("y".into(), "three".into(), true),
    ]);
    assert_eq!(sync::map_sync_v2_partition_id("x").1, None);
    assert_eq!(
        sync::map_sync_v2_partition_id("oneone/x"),
        ("one".into(), Some(false))
    );
    assert_eq!(
        sync::map_sync_v2_partition_id("group/x"),
        ("two".into(), Some(true))
    );
    assert_ne!(sync::map_sync_v2_partition_id("oneone/y").0, "three");
}
#[test]
fn stale_snapshot_cannot_overwrite_contact_or_kind() {
    let mut db = MessageStore::open(":memory:").unwrap();
    db.upsert_thread(&StoredThread {
        thread_id: "chat".into(),
        name: "New".into(),
        is_group: true,
        last_ts: 500,
        last_read_msg_id: "12".into(),
        ..Default::default()
    })
    .unwrap();
    let mut old = Thread {
        id: "chat".into(),
        name: "Old".into(),
        ..Default::default()
    };
    old.presentation.contact_name = true;
    persist_received_messages(&mut db, &[old]).unwrap();
    let stored = db.all_threads().unwrap().pop().unwrap();
    assert_eq!(
        (
            stored.name.as_str(),
            stored.is_group,
            stored.last_ts,
            stored.last_read_msg_id.as_str()
        ),
        ("New", true, 500, "12")
    );
}
fn message(id: &str) -> StoredMessage {
    StoredMessage {
        thread_id: id.to_owned(),
        msg_id: format!("m-{id}"),
        sender_id: "test".into(),
        sender_name: String::new(),
        text: "test".into(),
        msg_type: "webchat".into(),
        ts: 30,
        is_outgoing: false,
        raw_json: String::new(),
    }
}
#[test]
fn conflicting_mobile_batch_must_rollback() {
    let mut db = MessageStore::open(":memory:").unwrap();
    db.upsert_thread(&StoredThread {
        thread_id: "chat".into(),
        is_group: true,
        last_ts: 20,
        ..Default::default()
    })
    .unwrap();
    assert!(db
        .persist_mobile_batch(
            &Thread {
                id: "chat".into(),
                ..Default::default()
            },
            &[message("chat")],
            None
        )
        .is_err());
    assert_eq!(db.count_messages("chat").unwrap(), 0);
}
#[test]
fn persisted_coverage_is_independent_of_loaded_subset() {
    let mut db = MessageStore::open(":memory:").unwrap();
    for id in ["a", "b"] {
        db.persist_mobile_batch(
            &Thread {
                id: id.into(),
                ..Default::default()
            },
            &[message(id)],
            None,
        )
        .unwrap();
    }
    let mut loaded = Thread {
        id: "a".into(),
        ..Default::default()
    };
    db.hydrate_thread_page(&mut loaded, 1).unwrap();
    let persisted = db.persisted_conversation_count().unwrap();
    let in_memory = [loaded].iter().filter(|t| !t.messages.is_empty()).count();
    assert_eq!((persisted, in_memory), (2, 1));
    let visible =
        zalo_rust::gui::phone_sync_completion_message(0, in_memory, false, None, None, &[]);
    assert!(visible.contains("1 hội thoại"));
    assert!(zalo_rust::gui::persisted_summary(persisted).contains("2 hội thoại"));
}

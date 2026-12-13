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

#[test]
fn stale_sqlite_metadata_does_not_replace_newer_live_direct_chat() {
    use zalo_rust::store::persist_threads;
    let mut db = MessageStore::open(":memory:").unwrap();
    let mut old = Thread {
        id: "shared".into(),
        name: "Old group".into(),
        is_group: true,
        ..Default::default()
    };
    old.presentation.contact_name = true;
    persist_threads(&mut db, &[old.clone()]).unwrap();
    db.persist_mobile_batch(&old, &[message("shared")], None)
        .unwrap();
    let mut live = Thread {
        id: "shared".into(),
        name: "Live".into(),
        ..Default::default()
    };
    live.presentation.contact_name = true;
    live.presentation.last_message_ts = 500;
    for mode in 0..3 {
        let mut threads = vec![live.clone()];
        match mode {
            0 => db.hydrate_thread_summaries(&mut threads).unwrap(),
            1 => {
                db.hydrate_threads(&mut threads, 10).unwrap();
            }
            _ => {
                db.hydrate_single_thread(&mut threads[0], 10).unwrap();
            }
        }
        let t = &threads[0];
        assert_eq!(
            (
                t.name.as_str(),
                t.is_group,
                t.messages.len(),
                t.presentation.last_message_ts
            ),
            ("Live", false, 0, 500)
        );
    }
}

#[test]
fn old_gui_snapshot_does_not_rename_a_newer_group_or_rewind_read_point() {
    use zalo_rust::store::persist_threads;
    let mut db = MessageStore::open(":memory:").unwrap();
    db.upsert_thread(&StoredThread {
        thread_id: "shared".into(),
        name: "New".into(),
        is_group: true,
        last_ts: 500,
        last_read_msg_id: "20".into(),
        ..Default::default()
    })
    .unwrap();
    let mut old = Thread {
        id: "shared".into(),
        name: "Old".into(),
        ..Default::default()
    };
    old.presentation.contact_name = true;
    old.unread.last_seen_id = Some("10".into());
    persist_threads(&mut db, &[old]).unwrap();
    let t = db.all_threads().unwrap().pop().unwrap();
    assert_eq!(
        (t.name.as_str(), t.is_group, t.last_read_msg_id.as_str()),
        ("New", true, "20")
    );
}

#[test]
fn older_sqlite_preview_does_not_rewind_an_empty_live_preview() {
    let mut db = MessageStore::open(":memory:").unwrap();
    let mut t = Thread {
        id: "local".into(),
        ..Default::default()
    };
    db.persist_mobile_batch(&t, &[message("local")], None)
        .unwrap();
    t.presentation.last_message_ts = 500;
    let mut threads = vec![t];
    db.hydrate_thread_summaries(&mut threads).unwrap();
    assert_eq!(threads[0].presentation.last_message_ts, 500);
}

#[test]
fn matching_kind_accepts_a_later_read_marker_but_never_rewinds() {
    use zalo_rust::store::persist_threads;
    let mut db = MessageStore::open(":memory:").unwrap();
    let mut old = Thread {
        id: "local".into(),
        name: "Older alias".into(),
        ..Default::default()
    };
    old.presentation.contact_name = true;
    persist_threads(&mut db, &[old.clone()]).unwrap();
    db.persist_mobile_batch(&old, &[message("local")], None)
        .unwrap();
    let mut t = Thread {
        id: "local".into(),
        name: "Current alias".into(),
        ..Default::default()
    };
    t.presentation.contact_name = true;
    t.presentation.last_message_ts = 500;
    db.hydrate_single_thread(&mut t, 10).unwrap();
    assert_eq!(t.name, "Current alias");
    assert_eq!(t.messages.len(), 1);
    for marker in ["999999999999999999999", "1000000000000000000000", "100"] {
        t.unread.last_seen_id = Some(marker.to_owned());
        persist_threads(&mut db, &[t.clone()]).unwrap();
    }
    let stored = db.all_threads().unwrap().pop().unwrap();
    assert_eq!(stored.last_read_msg_id, "1000000000000000000000");
}

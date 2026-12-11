use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::store::{persist_threads, MessageStore};

#[test]
fn history_snapshot_rolls_back_and_can_retry_when_commit_fails() {
    let mut store = MessageStore::open(":memory:").unwrap();
    store
        .conn
        .execute_batch(
            "CREATE TABLE fixture_parent (id TEXT PRIMARY KEY);
             CREATE TABLE fixture_child (
                 id TEXT REFERENCES fixture_parent(id) DEFERRABLE INITIALLY DEFERRED
             );
             CREATE TRIGGER fixture_check AFTER INSERT ON messages
             BEGIN
                 INSERT INTO fixture_child (id) VALUES (NEW.msg_id);
             END;",
        )
        .unwrap();
    let snapshot = [Thread {
        id: "fixture-thread".into(),
        messages: vec![ChatMessage {
            id: "fixture-message".into(),
            text: "Synthetic history message".into(),
            ts: 1_793_425_680_000,
            ..Default::default()
        }],
        ..Default::default()
    }];

    assert!(persist_threads(&mut store, &snapshot).is_err());
    assert!(store.conn.is_autocommit(), "failed COMMIT left a transaction open");
    assert_eq!(store.count_messages("fixture-thread").unwrap(), 0);
    assert!(store.all_threads().unwrap().is_empty());

    store
        .conn
        .execute("INSERT INTO fixture_parent VALUES ('fixture-message')", [])
        .unwrap();
    assert_eq!(persist_threads(&mut store, &snapshot).unwrap(), 1);
    assert_eq!(persist_threads(&mut store, &snapshot).unwrap(), 0);
    assert_eq!(store.count_messages("fixture-thread").unwrap(), 1);
}

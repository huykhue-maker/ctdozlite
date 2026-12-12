//! Compare first delivery and duplicate delivery using the same production upsert.
use zalo_rust::store::{MessageStore, StoredMessage};

#[test]
#[ignore = "offline SQLite replay timings"]
fn synthetic_sqlite_replay() {
    let rows: Vec<_> = (0..2048)
        .map(|i| StoredMessage {
            msg_id: format!("fixture-{i}"),
            thread_id: "fixture-thread".into(),
            sender_id: "fixture-sender".into(),
            sender_name: "Synthetic".into(),
            text: format!("Synthetic message {i}"),
            msg_type: "chat.text".into(),
            ts: 1_793_425_680_000 + i,
            is_outgoing: false,
            raw_json: r#"{"synthetic":true}"#.into(),
        })
        .collect();
    let mut store = MessageStore::open(":memory:").unwrap();
    for pass in 0..=5 {
        let start = std::time::Instant::now();
        for row in &rows {
            assert_eq!(store.upsert_message(row).unwrap(), pass == 0);
        }
        let us = start.elapsed().as_micros();
        assert_eq!(store.count_messages("fixture-thread").unwrap(), rows.len());
        println!("SQLITE_REPLAY pass={pass} rows={} elapsed_us={us}", rows.len());
    }
    let mut restored = store.messages_for_all("fixture-thread").unwrap();
    restored.sort_by_key(|m| m.ts);
    assert_eq!(restored, rows);
}

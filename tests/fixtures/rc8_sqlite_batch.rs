use super::*;

fn fixture_thread() -> Thread {
    Thread {
        id: "fixture-thread".into(),
        ..Default::default()
    }
}

fn fixture_message(n: usize) -> StoredMessage {
    StoredMessage {
        msg_id: format!("fixture-message-{n}"),
        thread_id: "fixture-thread".into(),
        sender_id: "fixture-sender".into(),
        sender_name: "Synthetic".into(),
        text: format!("Synthetic message {n}"),
        msg_type: "chat.text".into(),
        ts: 1_793_425_680_000 + n as i64,
        is_outgoing: false,
        raw_json: "{}".into(),
    }
}

#[test]
fn write_failure_rolls_back_a_sync_page_including_earlier_inserts() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let existing = fixture_message(1);
    assert!(store.upsert_message(&existing).unwrap());
    store
        .conn
        .execute_batch(
            "CREATE TRIGGER fixture_update_fails BEFORE UPDATE ON messages
         BEGIN SELECT RAISE(ABORT, 'synthetic write failure'); END;",
        )
        .unwrap();
    let new = fixture_message(2);
    let mut changed = existing.clone();
    changed.text = "Synthetic update".into();

    assert!(store.persist_mobile_batch(&fixture_thread(), [&new, &changed], None).is_err());
    assert!(store.conn.is_autocommit());
    assert_eq!(
        store.messages_for_all("fixture-thread").unwrap(),
        vec![existing]
    );

    store
        .conn
        .execute_batch("DROP TRIGGER fixture_update_fails")
        .unwrap();
    assert_eq!(
        store.persist_mobile_batch(&fixture_thread(), [&new, &changed], None).unwrap(),
        1
    );
    assert_eq!(
        store.persist_mobile_batch(&fixture_thread(), [&new, &changed], None).unwrap(),
        0
    );
    assert_eq!(store.count_messages("fixture-thread").unwrap(), 2);
}

#[test]
fn competing_writer_leaves_page_clean_and_retryable() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("fixture-history.db");
    let mut store = MessageStore::open(path.to_str().unwrap()).unwrap();
    let competitor = Connection::open(&path).unwrap();
    store
        .conn
        .busy_timeout(std::time::Duration::from_millis(10))
        .unwrap();
    competitor.execute_batch("BEGIN IMMEDIATE").unwrap();
    let entry = fixture_message(1);
    assert!(store.persist_mobile_batch(&fixture_thread(), [&entry], None).is_err());
    assert!(store.conn.is_autocommit());
    assert_eq!(store.count_messages("fixture-thread").unwrap(), 0);
    competitor.execute_batch("ROLLBACK").unwrap();
    assert_eq!(store.persist_mobile_batch(&fixture_thread(), [&entry], None).unwrap(), 1);
    let check: String = store
        .conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .unwrap();
    assert_eq!(check, "ok");
}

#[test]
#[ignore = "synthetic SQLite WAL and elapsed-time comparison"]
fn synthetic_sync_v2_batch_benchmark() {
    let batch = (0..2_048).map(fixture_message).collect::<Vec<_>>();
    for batched in [false, true, true, false, false, true] {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("fixture-history.db");
        let mut store = MessageStore::open(path.to_str().unwrap()).unwrap();
        store
            .conn
            .execute_batch("PRAGMA wal_autocheckpoint = 0; PRAGMA wal_checkpoint(TRUNCATE);")
            .unwrap();
        let start = std::time::Instant::now();
        if batched {
            for rows in batch.chunks(256) {
                assert_eq!(store.persist_mobile_batch(&fixture_thread(), rows, None).unwrap(), rows.len());
            }
        } else {
            for row in &batch {
                assert!(store.upsert_message(row).unwrap());
            }
        }
        let elapsed = start.elapsed().as_micros();
        let wal = std::fs::metadata(temp.path().join("fixture-history.db-wal"))
            .unwrap()
            .len();
        assert_eq!(store.count_messages("fixture-thread").unwrap(), batch.len());
        println!(
            "SYNC_V2_BATCH batched={batched} rows={} elapsed_us={elapsed} wal_bytes={wal}",
            batch.len()
        );
    }
}

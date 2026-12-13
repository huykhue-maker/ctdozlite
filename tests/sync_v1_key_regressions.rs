//! Offline Sync V1 key compatibility and validation.

use base64::{engine::general_purpose::STANDARD, Engine};
use rsa::{pkcs8::DecodePublicKey, PublicKey};
use std::path::PathBuf;
use zalo_rust::{
    history_sync::{
        clear_sync_keys, generate_sync_public_key_for, get_sync_keys,
        import_mobile_backup_container,
    },
    session::Session,
};

// Synthetic directory and XZ stream, based on the two prefixes in re-notes/android-zdb4.md.
fn sample_archive(marker: u8) -> Vec<u8> {
    let mut bytes = b"ZDB4.0".to_vec();
    bytes.push(marker);
    bytes.resize(14, 0);
    bytes.extend(2u32.to_be_bytes());
    for (name, size) in [("11.db", 3u32), ("group_12.db", 4)] {
        bytes.extend((name.len() as u32).to_be_bytes());
        bytes.extend(name.as_bytes());
        bytes.extend(size.to_be_bytes());
    }
    lzma_rs::xz_compress(&mut &b"abcdefg"[..], &mut bytes).unwrap();
    bytes
}

#[test]
fn android_zdb4_and_legacy_headers_preserve_directory_and_xz_payload() {
    for marker in [0, 2] {
        let mut archive = sample_archive(marker);
        archive.extend([0u8; 10]);
        let decoded = zalo_rust::history_sync::decode_mobile_backup(&archive).unwrap();
        assert_eq!(decoded.files, [("11.db".into(), 3), ("group_12.db".into(), 4)]);
        assert_eq!(decoded.payload, b"abcdefg");
    }
}

#[test]
fn android_zdb4_rejects_unknown_headers_and_incomplete_archives() {
    use zalo_rust::history_sync::decode_mobile_backup;
    let archive = sample_archive(2);
    for len in 0..archive.len() {
        assert!(decode_mobile_backup(&archive[..len]).is_err(), "length {len}");
    }
    assert!(decode_mobile_backup(&sample_archive(1)).is_err());
    for offset in [0, 5, 14, 18, 27, 50] {
        let mut bad = archive.clone();
        bad[offset] ^= 0xff;
        assert!(decode_mobile_backup(&bad).is_err(), "offset {offset}");
    }
}

#[test]
fn android_archive_to_direct_inbox_survives_cold_start_and_reimport() {
    use rusqlite::Connection;
    use zalo_rust::chat::Thread;
    use zalo_rust::history_sync::{decode_mobile_backup, import_mobile_conversation, persist_sync_snapshot};
    use zalo_rust::store::MessageStore;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("fixture.db");
    {
        let db = Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE ChatContent (SenderId, CliMsgId, GlbMsgId, MsgType, TimeStamp, MsgContent, BinNet);
             INSERT INTO ChatContent VALUES
             (11, NULL, 12345, 0, 1790000000000, 'Tin thử đến', NULL),
             (22, 12346, NULL, 0, 1790000001000, 'Tin thử đi', NULL);",
        ).unwrap();
    }
    let database = std::fs::read(path).unwrap();
    let mut archive = b"ZDB4.0\x02".to_vec();
    archive.resize(14, 0);
    archive.extend(1u32.to_be_bytes());
    archive.extend(5u32.to_be_bytes());
    archive.extend(b"11.db");
    archive.extend((database.len() as u32).to_be_bytes());
    lzma_rs::xz_compress(&mut database.as_slice(), &mut archive).unwrap();
    let decoded = decode_mobile_backup(&archive).unwrap();
    assert_eq!(decoded.files, [("11.db".into(), database.len())]);
    let staged = temp.path().join("0.db");
    std::fs::write(&staged, decoded.payload).unwrap();
    let src = Connection::open(staged).unwrap();
    let history = temp.path().join("history.db");
    let contact = Thread { id: "user-1".into(), ..Default::default() };
    for expected in [2, 0] {
        let mut store = MessageStore::open(history.to_str().unwrap()).unwrap();
        let result = import_mobile_conversation(
            &src, &mut store, &contact, Some(11), &Default::default(), ("user-2", "Tôi"),
        ).unwrap();
        assert_eq!(result, Some((expected, 0)));
        drop(store);
        let mut store = MessageStore::open(history.to_str().unwrap()).unwrap();
        let mut sidebar = Vec::new();
        assert_eq!(persist_sync_snapshot(&mut store, &mut sidebar).unwrap(), 0);
        assert_eq!(sidebar.len(), 1);
        assert_eq!(sidebar[0].id, "user-1");
        assert!(!sidebar[0].is_group);
        assert_eq!(sidebar[0].messages.len(), 2);
        assert_eq!(sidebar[0].messages[0].text, "Tin thử đến");
        assert!(!sidebar[0].messages[0].is_outgoing);
        assert!(sidebar[0].messages[1].is_outgoing);
        assert_eq!(sidebar[0].sidebar_activity_ts(), 1790000001000);
    }
}

#[test]
fn android_unknown_schema_does_not_look_like_an_empty_successful_import() {
    let src = rusqlite::Connection::open_in_memory().unwrap();
    let mut store = zalo_rust::store::MessageStore::open(":memory:").unwrap();
    let outcome = zalo_rust::history_sync::import_mobile_conversation(
        &src, &mut store, &Default::default(), None, &Default::default(), ("user-2", "Tôi"),
    ).unwrap();
    assert!(outcome.is_none());
    assert!(store.all_threads().unwrap().is_empty());
}

struct RestoreDirectory(PathBuf);

impl Drop for RestoreDirectory {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

#[tokio::test]
async fn sync_v1_reuses_saved_rsa_key_and_keeps_request_independent_of_key_length() {
    let fixture = tempfile::tempdir().unwrap();
    let _restore = RestoreDirectory(std::env::current_dir().unwrap());
    std::env::set_current_dir(fixture.path()).unwrap();

    let encoded_public = generate_sync_public_key_for("1000000000000000001");
    let public =
        PublicKey::from_public_key_der(&STANDARD.decode(&encoded_public).unwrap()).unwrap();
    clear_sync_keys();
    assert_eq!(
        generate_sync_public_key_for("1000000000000000001"),
        encoded_public
    );
    let (private, _) = get_sync_keys().unwrap();
    let backup_key = [7; 16];
    let ciphertext = public.pkcs1v15_encrypt(&backup_key).unwrap();
    assert_eq!(private.pkcs1v15_decrypt(&ciphertext).unwrap(), backup_key);

    let session = Session::new(false, false, false).unwrap();
    use zalo_rust::history_sync::BackupFailure;
    let error = import_mobile_backup_container(&session, "invalid fixture URL", "invalid-key!")
        .await
        .unwrap_err();
    assert_eq!(error.downcast_ref::<BackupFailure>(), Some(&BackupFailure::Decrypt));
    assert!(!format!("{error:#}").contains("invalid-key"));
    for key in [backup_key.as_slice(), b"short"] {
        let encrypted = STANDARD.encode(public.pkcs1v15_encrypt(key).unwrap());
        let error = import_mobile_backup_container(&session, "invalid fixture URL", &encrypted)
            .await
            .unwrap_err();
        assert_eq!(error.downcast_ref::<BackupFailure>(), Some(&BackupFailure::Download));
        assert!(!format!("{error:#}").contains("invalid fixture URL"));
        assert!(error
            .downcast_ref::<reqwest::Error>()
            .is_some_and(reqwest::Error::is_builder));
    }
    // Exercise the actual downloader without sharing the process-wide V1 keys across tests.
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use zalo_rust::history_sync::BackupFailure::*;
    let mut session = session;
    session.http = reqwest::Client::builder().no_proxy().build().unwrap();
    let encrypted = STANDARD.encode(ciphertext);
    for (status, length, expected, label) in [
        (401, 7, DownloadDenied, "DENIED"),
        (403, 7, DownloadDenied, "DENIED"),
        (429, 7, DownloadLimited, "LIMITED"),
        (404, 7, DownloadMissing, "MISSING"),
        (410, 7, DownloadMissing, "MISSING"),
        (503, 7, DownloadHttp, "HTTP"),
        (200, 8, DownloadBody, "BODY"),
        (200, 7, DownloadShort, "SHORT"),
    ] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/fixture-private", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0; 4096];
            assert!(stream.read(&mut buf).await.unwrap() > 0);
            let reply = format!("HTTP/1.1 {status} Test\r\nContent-Length: {length}\r\nConnection: close\r\n\r\nprivate");
            stream.write_all(reply.as_bytes()).await.unwrap();
        });
        let error = import_mobile_backup_container(&session, &url, &encrypted).await.unwrap_err();
        task.await.unwrap();
        assert_eq!(error.downcast_ref::<BackupFailure>(), Some(&expected));
        assert!(!format!("{error:#}").contains("private"));
        assert_eq!(serde_json::to_value(expected.event()).unwrap(), "SYNC_V1_DOWNLOAD_FAILED");
        assert_eq!(
            serde_json::to_value(expected.download_detail().unwrap()).unwrap(),
            format!("SYNC_V1_DOWNLOAD_{label}")
        );
    }
}

#[test]
fn v1_archive_failures_distinguish_directory_from_compressed_data() {
    use zalo_rust::history_sync::{decode_mobile_backup, BackupFailure};
    let mut truncated = sample_archive(2);
    truncated.truncate(truncated.len() - 3);
    for (bytes, expected) in [
        (sample_archive(9), BackupFailure::Directory),
        (truncated, BackupFailure::Decompress),
    ] {
        let error = decode_mobile_backup(&bytes).err().unwrap();
        assert_eq!(error.downcast_ref::<BackupFailure>(), Some(&expected));
        assert!(!error.to_string().contains("11.db"));
    }
}

#[test]
fn v1_failed_second_batch_reports_only_committed_rows_and_hides_sqlite_details() {
    use zalo_rust::chat::Thread;
    use zalo_rust::history_sync::{import_mobile_conversation, BackupFailure};
    use zalo_rust::store::MessageStore;
    let source = rusqlite::Connection::open_in_memory().unwrap();
    source.execute_batch(
        "CREATE TABLE ChatContent (SenderId, CliMsgId, GlbMsgId, MsgType, TimeStamp, MsgContent, BinNet);
         WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<257)
         INSERT INTO ChatContent SELECT 11, NULL, i, 0, i, 'fixture-text', NULL FROM ids;"
    ).unwrap();
    let mut destination = MessageStore::open(":memory:").unwrap();
    destination
        .conn
        .execute_batch(
            "CREATE TRIGGER fail_last BEFORE INSERT ON messages WHEN NEW.msg_id='257'
         BEGIN SELECT RAISE(ABORT, 'fixture-private-detail'); END;",
        )
        .unwrap();
    let thread = Thread {
        id: "user-1".into(),
        ..Default::default()
    };
    let import = |store: &mut MessageStore| {
        import_mobile_conversation(
            &source,
            store,
            &thread,
            Some(11),
            &Default::default(),
            ("user-2", "Test"),
        )
    };
    let error = import(&mut destination).unwrap_err();
    assert_eq!(
        error.downcast_ref::<BackupFailure>(),
        Some(&BackupFailure::Storage(256))
    );
    assert!(error.to_string().contains("256"));
    assert!(!format!("{error:#}").contains("fixture-"));
    assert_eq!(destination.count_messages("user-1").unwrap(), 256);
    destination
        .conn
        .execute_batch("DROP TRIGGER fail_last")
        .unwrap();
    assert_eq!(import(&mut destination).unwrap(), Some((1, 0)));
    assert_eq!(import(&mut destination).unwrap(), Some((0, 0)));
    assert_eq!(destination.count_messages("user-1").unwrap(), 257);
}

#[test]
fn v1_diagnostics_emit_allowlisted_steps_without_dynamic_fields() {
    use zalo_rust::history_sync::BackupFailure::*;
    for (error, code) in [
        (Download, "DOWNLOAD"),
        (Decrypt, "DECRYPT"),
        (Directory, "DIRECTORY"),
        (Decompress, "DECOMPRESS"),
        (Staging, "STAGING"),
        (Mapping(19), "MAPPING"),
        (Conversation(19), "CONVERSATION"),
        (Storage(19), "STORAGE"),
    ] {
        let event = serde_json::to_value(error.event()).unwrap();
        assert_eq!(event, format!("SYNC_V1_{code}_FAILED"));
    }
}

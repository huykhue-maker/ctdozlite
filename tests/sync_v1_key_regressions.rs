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
    for key in [backup_key.as_slice(), b"short"] {
        let encrypted = STANDARD.encode(public.pkcs1v15_encrypt(key).unwrap());
        let error = import_mobile_backup_container(&session, "invalid fixture URL", &encrypted)
            .await
            .unwrap_err();
        assert!(error
            .downcast_ref::<reqwest::Error>()
            .is_some_and(reqwest::Error::is_builder));
    }
}

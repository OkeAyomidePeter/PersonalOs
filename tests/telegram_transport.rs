mod common;

use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;

use common::TestDb;
use personal_os::errors::{AppError, BackupError, IntegrationError};
use personal_os::infrastructure::backup::restore::{
    create_local_encrypted_backup, restore_from_file,
};
use personal_os::infrastructure::secret_store::SecretStore;
use personal_os::infrastructure::telegram::client::{
    download_encrypted_backup, test_connection, upload_encrypted_backup,
};
use personal_os::infrastructure::telegram::credentials::{
    delete_bot_token, load_bot_token, store_bot_token,
};
use personal_os::infrastructure::telegram::transport::{
    TelegramBotInfo, TelegramTransport, TelegramUploadedFile,
};
use zeroize::Zeroizing;

#[derive(Default)]
struct MemorySecretStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl SecretStore for MemorySecretStore {
    fn store_secret(&self, key: &str, secret: &str) -> Result<(), AppError> {
        self.secrets
            .lock()
            .expect("lock")
            .insert(key.to_owned(), secret.to_owned());
        Ok(())
    }

    fn load_secret(&self, key: &str) -> Result<Option<Zeroizing<String>>, AppError> {
        Ok(self
            .secrets
            .lock()
            .expect("lock")
            .get(key)
            .cloned()
            .map(Zeroizing::new))
    }

    fn delete_secret(&self, key: &str) -> Result<(), AppError> {
        self.secrets.lock().expect("lock").remove(key);
        Ok(())
    }
}

struct FakeTelegramTransport {
    fail_mode: Mutex<Option<&'static str>>,
    stored: Mutex<HashMap<String, Vec<u8>>>,
}

impl FakeTelegramTransport {
    fn new() -> Self {
        Self {
            fail_mode: Mutex::new(None),
            stored: Mutex::new(HashMap::new()),
        }
    }

    fn set_fail(&self, mode: Option<&'static str>) {
        *self.fail_mode.lock().expect("lock") = mode;
    }
}

impl TelegramTransport for FakeTelegramTransport {
    fn get_me(&self, token: &str) -> Result<TelegramBotInfo, AppError> {
        if let Some(mode) = *self.fail_mode.lock().expect("lock") {
            return Err(IntegrationError::Transport(mode.to_owned()).into());
        }
        if token != "valid-token" {
            return Err(IntegrationError::Transport("Unauthorized".to_owned()).into());
        }
        Ok(TelegramBotInfo {
            username: "personal_os_test_bot".to_owned(),
        })
    }

    fn send_document(
        &self,
        token: &str,
        _chat_id: &str,
        _file_name: &str,
        encrypted_bytes: &[u8],
    ) -> Result<TelegramUploadedFile, AppError> {
        if let Some(mode) = *self.fail_mode.lock().expect("lock") {
            return Err(IntegrationError::Transport(mode.to_owned()).into());
        }
        if token != "valid-token" {
            return Err(IntegrationError::Transport("Unauthorized".to_owned()).into());
        }
        assert!(encrypted_bytes.starts_with(b"POSBACKUP"));
        let file_id = "tg-file-1".to_owned();
        self.stored
            .lock()
            .expect("lock")
            .insert(file_id.clone(), encrypted_bytes.to_vec());
        Ok(TelegramUploadedFile {
            file_id,
            message_id: 42,
        })
    }

    fn get_file_path(&self, _token: &str, file_id: &str) -> Result<String, AppError> {
        if let Some(mode) = *self.fail_mode.lock().expect("lock") {
            return Err(IntegrationError::Transport(mode.to_owned()).into());
        }
        if self.stored.lock().expect("lock").contains_key(file_id) {
            Ok(format!("documents/{file_id}.posbackup"))
        } else {
            Err(IntegrationError::Transport("Bad Request: invalid file_id".to_owned()).into())
        }
    }

    fn download_file(&self, _token: &str, file_path: &str) -> Result<Vec<u8>, AppError> {
        if let Some(mode) = *self.fail_mode.lock().expect("lock") {
            return Err(IntegrationError::Transport(mode.to_owned()).into());
        }
        let id = file_path
            .strip_prefix("documents/")
            .and_then(|s| s.strip_suffix(".posbackup"))
            .unwrap_or("");
        self.stored
            .lock()
            .expect("lock")
            .get(id)
            .cloned()
            .ok_or_else(|| IntegrationError::Transport("file missing".to_owned()).into())
    }
}

#[test]
fn e2e_10_telegram_credentials_upload_download_and_failures() {
    let store = MemorySecretStore::default();
    assert!(load_bot_token(&store).expect("load").is_none());
    store_bot_token(&store, "  valid-token  ").expect("store");
    assert_eq!(
        load_bot_token(&store)
            .expect("load")
            .as_deref()
            .map(|s| s.as_str()),
        Some("valid-token")
    );

    let transport = FakeTelegramTransport::new();
    let info = test_connection(&transport, "valid-token").expect("valid token");
    assert_eq!(info.username, "personal_os_test_bot");
    assert!(test_connection(&transport, "revoked").is_err());

    let db = TestDb::new();
    let backup_path = db.dirs.backups_dir().join("tg.posbackup");
    create_local_encrypted_backup(&db.path(), &backup_path, "pass123").expect("backup");

    // Refuses to upload raw unencrypted SQLite file
    let unencrypted_err = upload_encrypted_backup(&transport, "valid-token", "12345", &db.path())
        .expect_err("must reject unencrypted db");
    assert!(matches!(
        unencrypted_err,
        AppError::Backup(BackupError::InvalidFormat(_))
    ));

    // Upload encrypted backup
    let uploaded =
        upload_encrypted_backup(&transport, "valid-token", "12345", &backup_path).expect("upload");
    assert_eq!(uploaded.file_id, "tg-file-1");

    // Download and restore
    let downloaded_path = db.dirs.backups_dir().join("downloaded.posbackup");
    download_encrypted_backup(
        &transport,
        "valid-token",
        &uploaded.file_id,
        &downloaded_path,
    )
    .expect("download");
    assert!(
        fs::read(&downloaded_path)
            .expect("read")
            .starts_with(b"POSBACKUP")
    );

    let target = TestDb::new();
    restore_from_file(
        &downloaded_path,
        "pass123",
        &target.path(),
        None,
        common::NOW_MS + 1000,
    )
    .expect("restore downloaded backup");

    // Simulate timeout / rate limit / missing file
    transport.set_fail(Some("Telegram rate limit exceeded"));
    assert!(matches!(
        test_connection(&transport, "valid-token"),
        Err(AppError::Integration(IntegrationError::Transport(_)))
    ));
    transport.set_fail(None);
    assert!(
        download_encrypted_backup(&transport, "valid-token", "missing-id", &downloaded_path)
            .is_err()
    );

    delete_bot_token(&store).expect("delete");
    assert!(load_bot_token(&store).expect("load").is_none());
}

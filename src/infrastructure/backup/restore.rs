use std::fs;
use std::path::{Path, PathBuf};

use crate::errors::{AppError, BackupError};
use crate::infrastructure::backup::encryption::{decrypt_backup, encrypt_backup};
use crate::infrastructure::backup::format::{AEAD_TAG_LEN, HEADER_LEN, MAX_BACKUP_PLAINTEXT_BYTES};
use crate::infrastructure::backup::snapshot::create_sqlite_snapshot;
use crate::infrastructure::backup::validation::validate_decrypted_database;
use crate::storage::connection::{open_database, run_integrity_check};
use crate::storage::migrations::{
    apply_pending_migrations, verify_expected_tables, verify_supported_schema,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupFileInfo {
    pub path: PathBuf,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreInfo {
    pub restored_schema_version: i64,
    pub safety_backup_path: Option<PathBuf>,
}

struct TempCleanup(PathBuf);

impl Drop for TempCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn create_local_encrypted_backup(
    live_db_path: &Path,
    target_path: &Path,
    passphrase: &str,
) -> Result<BackupFileInfo, AppError> {
    if passphrase.trim().is_empty() {
        return Err(
            BackupError::InvalidPassphrase("passphrase must not be blank".to_owned()).into(),
        );
    }
    let parent = target_path.parent().ok_or_else(|| {
        BackupError::Operation("backup target path has no parent directory".to_owned())
    })?;
    fs::create_dir_all(parent).map_err(|err| {
        BackupError::Operation(format!("could not create backup directory: {err}"))
    })?;

    let unique = uuid::Uuid::new_v4();
    let snapshot_path = parent.join(format!(".snapshot-{unique}.sqlite3.tmp"));
    let cipher_tmp_path = parent.join(format!(".backup-{unique}.posbackup.tmp"));
    let _snap_guard = TempCleanup(snapshot_path.clone());
    let _cipher_guard = TempCleanup(cipher_tmp_path.clone());

    let snap_info = create_sqlite_snapshot(live_db_path, &snapshot_path)?;
    if snap_info.size_bytes > MAX_BACKUP_PLAINTEXT_BYTES {
        return Err(BackupError::SizeLimitExceeded {
            actual_bytes: snap_info.size_bytes,
            max_bytes: MAX_BACKUP_PLAINTEXT_BYTES,
        }
        .into());
    }

    let plaintext = fs::read(&snapshot_path)
        .map_err(|err| BackupError::Operation(format!("could not read snapshot: {err}")))?;
    let _ = fs::remove_file(&snapshot_path);

    let encrypted = encrypt_backup(&plaintext, passphrase)?;
    // Verify the produced envelope decrypts before committing it.
    let _verified = decrypt_backup(&encrypted, passphrase)?;

    fs::write(&cipher_tmp_path, &encrypted).map_err(|err| {
        BackupError::Operation(format!("could not write encrypted backup: {err}"))
    })?;
    set_private_file_permissions(&cipher_tmp_path);

    fs::rename(&cipher_tmp_path, target_path)
        .map_err(|err| BackupError::Operation(format!("could not finalise backup file: {err}")))?;

    let size_bytes = u64::try_from(encrypted.len()).unwrap_or(0);
    Ok(BackupFileInfo {
        path: target_path.to_path_buf(),
        size_bytes,
    })
}

pub fn restore_from_file(
    backup_path: &Path,
    passphrase: &str,
    live_db_path: &Path,
    safety_backup_path: Option<&Path>,
    now_ms: i64,
) -> Result<RestoreInfo, AppError> {
    let meta = fs::metadata(backup_path)
        .map_err(|err| BackupError::Operation(format!("could not read backup file: {err}")))?;
    let max_file_size = HEADER_LEN as u64 + MAX_BACKUP_PLAINTEXT_BYTES + AEAD_TAG_LEN as u64;
    if meta.len() > max_file_size {
        return Err(BackupError::SizeLimitExceeded {
            actual_bytes: meta.len(),
            max_bytes: max_file_size,
        }
        .into());
    }

    let envelope = fs::read(backup_path)
        .map_err(|err| BackupError::Operation(format!("could not read backup file: {err}")))?;
    let plaintext = decrypt_backup(&envelope, passphrase)?;

    let live_parent = live_db_path.parent().ok_or_else(|| {
        BackupError::Operation("live database path has no parent directory".to_owned())
    })?;
    let unique = uuid::Uuid::new_v4();
    let temp_db_path = live_parent.join(format!(".restore-{unique}.sqlite3.tmp"));
    let _temp_guard = TempCleanup(temp_db_path.clone());

    fs::write(&temp_db_path, &*plaintext).map_err(|err| {
        BackupError::Operation(format!("could not write temporary database: {err}"))
    })?;
    set_private_file_permissions(&temp_db_path);

    let initial_version = validate_decrypted_database(&temp_db_path)?;
    {
        let mut temp_conn = open_database(&temp_db_path)?;
        apply_pending_migrations(&mut temp_conn, now_ms)?;
        verify_supported_schema(&temp_conn)?;
        verify_expected_tables(&temp_conn)?;
    }

    let created_safety = if live_db_path.exists()
        && let Some(safety_path) = safety_backup_path
    {
        create_local_encrypted_backup(live_db_path, safety_path, passphrase)?;
        Some(safety_path.to_path_buf())
    } else {
        None
    };

    safe_replace_database(&temp_db_path, live_db_path)?;

    let reopened = open_database(live_db_path)?;
    run_integrity_check(&reopened)?;
    verify_supported_schema(&reopened)?;
    verify_expected_tables(&reopened)?;

    Ok(RestoreInfo {
        restored_schema_version: initial_version,
        safety_backup_path: created_safety,
    })
}

pub fn safe_replace_database(temp_path: &Path, live_path: &Path) -> Result<(), AppError> {
    let parent = live_path.parent().ok_or_else(|| {
        BackupError::Operation("live database path has no parent directory".to_owned())
    })?;
    let previous_path = parent.join(format!(".previous-{}.sqlite3.tmp", uuid::Uuid::new_v4()));

    remove_wal_sidecars(live_path);
    if live_path.exists() {
        fs::rename(live_path, &previous_path).map_err(|err| {
            BackupError::Operation(format!("could not stage existing database for swap: {err}"))
        })?;
    }

    if let Err(err) = fs::rename(temp_path, live_path) {
        if previous_path.exists() {
            let _ = fs::rename(&previous_path, live_path);
        }
        return Err(BackupError::Operation(format!(
            "could not move restored database into place: {err}"
        ))
        .into());
    }

    if previous_path.exists() {
        let _ = fs::remove_file(&previous_path);
    }
    remove_wal_sidecars(live_path);
    Ok(())
}

fn remove_wal_sidecars(db_path: &Path) {
    let base = db_path.to_string_lossy();
    let _ = fs::remove_file(format!("{base}-wal"));
    let _ = fs::remove_file(format!("{base}-shm"));
}

#[cfg(unix)]
fn set_private_file_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn set_private_file_permissions(_path: &Path) {}

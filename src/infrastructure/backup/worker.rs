use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use zeroize::Zeroizing;

use crate::errors::to_user_message;
use crate::infrastructure::backup::restore::{create_local_encrypted_backup, restore_from_file};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackupWorkerMessage {
    Started {
        job_id: u64,
    },
    Progress {
        job_id: u64,
        stage: String,
    },
    Succeeded {
        job_id: u64,
        summary: String,
        file_path: Option<PathBuf>,
    },
    Failed {
        job_id: u64,
        message: String,
    },
}

pub fn start_local_backup_job(
    job_id: u64,
    live_db_path: PathBuf,
    target_path: PathBuf,
    passphrase: Zeroizing<String>,
) -> Receiver<BackupWorkerMessage> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(BackupWorkerMessage::Started { job_id });
        let _ = tx.send(BackupWorkerMessage::Progress {
            job_id,
            stage: "Creating SQLite snapshot and encrypting...".to_owned(),
        });
        match create_local_encrypted_backup(&live_db_path, &target_path, &passphrase) {
            Ok(info) => {
                let _ = tx.send(BackupWorkerMessage::Succeeded {
                    job_id,
                    summary: format!(
                        "Encrypted backup saved ({} bytes): {}",
                        info.size_bytes,
                        info.path.display()
                    ),
                    file_path: Some(info.path),
                });
            }
            Err(err) => {
                let _ = tx.send(BackupWorkerMessage::Failed {
                    job_id,
                    message: to_user_message(&err).detail,
                });
            }
        }
    });
    rx
}

pub fn start_local_restore_job(
    job_id: u64,
    backup_path: PathBuf,
    passphrase: Zeroizing<String>,
    live_db_path: PathBuf,
    safety_backup_path: Option<PathBuf>,
    now_ms: i64,
) -> Receiver<BackupWorkerMessage> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(BackupWorkerMessage::Started { job_id });
        let _ = tx.send(BackupWorkerMessage::Progress {
            job_id,
            stage: "Decrypting and verifying backup...".to_owned(),
        });
        match restore_from_file(
            &backup_path,
            &passphrase,
            &live_db_path,
            safety_backup_path.as_deref(),
            now_ms,
        ) {
            Ok(info) => {
                let _ = tx.send(BackupWorkerMessage::Succeeded {
                    job_id,
                    summary: format!(
                        "Database restored (backup schema v{}).",
                        info.restored_schema_version
                    ),
                    file_path: info.safety_backup_path,
                });
            }
            Err(err) => {
                let _ = tx.send(BackupWorkerMessage::Failed {
                    job_id,
                    message: to_user_message(&err).detail,
                });
            }
        }
    });
    rx
}

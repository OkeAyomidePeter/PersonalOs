use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rusqlite::backup::Backup;

use crate::errors::{AppError, BackupError};
use crate::storage::connection::{configure_connection, map_sqlite_error, run_integrity_check};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub path: PathBuf,
    pub size_bytes: u64,
}

pub fn create_sqlite_snapshot(
    source_path: &Path,
    target_path: &Path,
) -> Result<SnapshotInfo, AppError> {
    if !source_path.exists() {
        return Err(
            BackupError::Operation("source database file does not exist".to_owned()).into(),
        );
    }
    let src = Connection::open_with_flags(source_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(map_sqlite_error)?;
    configure_connection(&src)?;

    let mut dst = Connection::open(target_path).map_err(map_sqlite_error)?;
    let backup = Backup::new(&src, &mut dst).map_err(map_sqlite_error)?;
    backup
        .run_to_completion(100, std::time::Duration::from_millis(5), None)
        .map_err(map_sqlite_error)?;
    drop(backup);
    drop(dst);
    drop(src);

    verify_sqlite_snapshot(target_path)?;
    let meta = std::fs::metadata(target_path).map_err(|err| {
        BackupError::Operation(format!("could not read snapshot metadata: {err}"))
    })?;
    Ok(SnapshotInfo {
        path: target_path.to_path_buf(),
        size_bytes: meta.len(),
    })
}

pub fn verify_sqlite_snapshot(path: &Path) -> Result<(), AppError> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(map_sqlite_error)?;
    run_integrity_check(&conn)
}

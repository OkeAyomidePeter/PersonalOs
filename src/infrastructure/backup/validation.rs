use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::errors::{AppError, BackupError};
use crate::storage::connection::{map_sqlite_error, run_integrity_check};
use crate::storage::migrations::{
    current_schema_version, verify_expected_tables, verify_supported_schema,
};

pub fn validate_decrypted_database(path: &Path) -> Result<i64, AppError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(map_sqlite_error)?;
    run_integrity_check(&conn)?;
    verify_supported_schema(&conn)?;
    let version = current_schema_version(&conn)?;
    if version == 0 {
        return Err(BackupError::InvalidFormat(
            "decrypted database has no Personal OS schema version".to_owned(),
        )
        .into());
    }
    let has_settings: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'app_settings'",
            [],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    if has_settings == 0 {
        return Err(BackupError::InvalidFormat(
            "decrypted database is missing core Personal OS tables".to_owned(),
        )
        .into());
    }
    if version == crate::storage::migrations::SUPPORTED_SCHEMA_VERSION {
        verify_expected_tables(&conn)?;
    }
    Ok(version)
}

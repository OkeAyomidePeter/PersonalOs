use std::path::Path;

use rusqlite::{Connection, ErrorCode};

use crate::errors::{AppError, StorageError};

/// Open the SQLite database and apply the required connection configuration.
/// The parent directory must already exist; the database file is never created
/// in an implicit fallback location.
pub fn open_database(path: &Path) -> Result<Connection, AppError> {
    let connection = Connection::open(path).map_err(|error| StorageError::Open {
        path: path.display().to_string(),
        message: error.to_string(),
    })?;
    configure_connection(&connection)?;
    restrict_database_file_permissions(path)?;
    Ok(connection)
}

/// Apply and verify the mandatory PRAGMAs on a connection.
pub fn configure_connection(connection: &Connection) -> Result<(), AppError> {
    connection
        .execute_batch(
            "PRAGMA foreign_keys = ON;\
             PRAGMA busy_timeout = 5000;\
             PRAGMA trusted_schema = OFF;",
        )
        .map_err(map_sqlite_error)?;

    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(map_sqlite_error)?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(StorageError::JournalMode {
            reported: journal_mode,
        }
        .into());
    }

    connection
        .execute_batch("PRAGMA synchronous = FULL;")
        .map_err(map_sqlite_error)?;

    let foreign_keys: i64 = pragma_i64(connection, "foreign_keys")?;
    let busy_timeout: i64 = pragma_i64(connection, "busy_timeout")?;
    let trusted_schema: i64 = pragma_i64(connection, "trusted_schema")?;
    let synchronous: i64 = pragma_i64(connection, "synchronous")?;

    if foreign_keys != 1 || busy_timeout != 5_000 || trusted_schema != 0 || synchronous != 2 {
        return Err(StorageError::Configuration {
            details: format!(
                "foreign_keys={foreign_keys}, busy_timeout={busy_timeout}, trusted_schema={trusted_schema}, synchronous={synchronous}"
            ),
        }
        .into());
    }

    Ok(())
}

fn pragma_i64(connection: &Connection, pragma: &str) -> Result<i64, AppError> {
    connection
        .pragma_query_value(None, pragma, |row| row.get(0))
        .map_err(map_sqlite_error)
}

/// Run SQLite's quick integrity check. A corrupt database is reported without
/// being modified or deleted.
pub fn run_integrity_check(connection: &Connection) -> Result<(), AppError> {
    let mut statement = connection
        .prepare("PRAGMA quick_check")
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(map_sqlite_error)?;

    let mut messages = Vec::new();
    for row in rows {
        messages.push(row.map_err(map_sqlite_error)?);
    }

    if messages.len() == 1 && messages[0].eq_ignore_ascii_case("ok") {
        Ok(())
    } else if messages.is_empty() {
        Err(StorageError::IntegrityCheck {
            details: "quick_check returned no result".to_owned(),
        }
        .into())
    } else {
        Err(StorageError::IntegrityCheck {
            details: messages.join("; "),
        }
        .into())
    }
}

pub(crate) fn map_sqlite_error(error: rusqlite::Error) -> AppError {
    if let rusqlite::Error::FromSqlConversionFailure(_, _, source) = error {
        return match source.downcast::<AppError>() {
            Ok(app_error) => *app_error,
            Err(other) => StorageError::Operation {
                message: other.to_string(),
            }
            .into(),
        };
    }
    if let rusqlite::Error::SqliteFailure(failure, _) = &error
        && matches!(
            failure.code,
            ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt
        )
    {
        return StorageError::NotADatabase.into();
    }
    StorageError::Operation {
        message: error.to_string(),
    }
    .into()
}

#[cfg(unix)]
fn restrict_database_file_permissions(path: &Path) -> Result<(), AppError> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    if !path.exists() {
        return Ok(());
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|error| {
        StorageError::Permissions {
            path: path.display().to_string(),
            message: error.to_string(),
        }
        .into()
    })
}

#[cfg(not(unix))]
fn restrict_database_file_permissions(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_temp() -> (tempfile::TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = open_database(&temp.path().join("test.sqlite3")).expect("open database");
        (temp, connection)
    }

    #[test]
    fn applies_and_verifies_required_pragmas() {
        let (_temp, connection) = open_temp();

        let foreign_keys: i64 = pragma_i64(&connection, "foreign_keys").expect("foreign keys");
        let busy_timeout: i64 = pragma_i64(&connection, "busy_timeout").expect("busy timeout");
        let trusted_schema: i64 =
            pragma_i64(&connection, "trusted_schema").expect("trusted schema");
        let synchronous: i64 = pragma_i64(&connection, "synchronous").expect("synchronous");
        let journal_mode: String = connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .expect("journal mode");

        assert_eq!(foreign_keys, 1);
        assert_eq!(busy_timeout, 5_000);
        assert_eq!(trusted_schema, 0);
        assert_eq!(synchronous, 2);
        assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
    }

    #[test]
    fn integrity_check_passes_for_new_database() {
        let (_temp, connection) = open_temp();
        run_integrity_check(&connection).expect("healthy database");
    }

    #[test]
    fn corruption_is_reported_without_deleting_the_file() {
        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("corrupt.sqlite3");
        std::fs::write(&path, b"this is not a sqlite database").expect("write corrupt file");

        let error = match open_database(&path) {
            Ok(connection) => run_integrity_check(&connection).expect_err("must fail"),
            Err(error) => error,
        };

        assert!(matches!(
            error,
            AppError::Storage(StorageError::NotADatabase)
                | AppError::Storage(StorageError::IntegrityCheck { .. })
        ));
        assert!(path.exists(), "corrupt database must be retained");
        assert_eq!(
            std::fs::read(&path).expect("read corrupt file"),
            b"this is not a sqlite database"
        );
    }

    #[cfg(unix)]
    #[test]
    fn restricts_database_file_to_the_current_user() {
        use std::os::unix::fs::PermissionsExt;

        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("test.sqlite3");
        let _connection = open_database(&path).expect("open database");

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

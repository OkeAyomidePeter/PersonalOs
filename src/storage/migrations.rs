use rusqlite::{Connection, params};

use crate::errors::{AppError, StorageError};
use crate::storage::connection::map_sqlite_error;

/// A migration compiled into the application binary.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_initial_schema",
        sql: include_str!("../../migrations/0001_initial_schema.sql"),
    },
    Migration {
        version: 2,
        name: "0002_knowledge_relation_symmetry",
        sql: include_str!("../../migrations/0002_knowledge_relation_symmetry.sql"),
    },
    Migration {
        version: 3,
        name: "0003_add_engagement",
        sql: include_str!("../../migrations/0003_add_engagement.sql"),
    },
    Migration {
        version: 4,
        name: "0004_add_backup_history",
        sql: include_str!("../../migrations/0004_add_backup_history.sql"),
    },
    Migration {
        version: 5,
        name: "0005_add_onboarding_flag",
        sql: include_str!("../../migrations/0005_add_onboarding_flag.sql"),
    },
];

pub const SUPPORTED_SCHEMA_VERSION: i64 = 5;

/// Read the mirrored schema version from `PRAGMA user_version`.
pub fn current_schema_version(connection: &Connection) -> Result<i64, AppError> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(map_sqlite_error)
}

/// Validate that this executable understands the database schema and that the
/// migration bookkeeping is internally consistent. Does not apply migrations.
pub fn verify_supported_schema(connection: &Connection) -> Result<(), AppError> {
    verify_state(connection, MIGRATIONS)
}

/// Apply every migration this build knows about, each inside its own
/// transaction. A failed migration is rolled back and the previous schema stays
/// usable.
pub fn apply_pending_migrations(connection: &mut Connection, now_ms: i64) -> Result<(), AppError> {
    apply_migrations(connection, MIGRATIONS, now_ms)
}

pub(crate) fn apply_migrations(
    connection: &mut Connection,
    migrations: &[Migration],
    now_ms: i64,
) -> Result<(), AppError> {
    ensure_migration_table(connection)?;
    verify_state(connection, migrations)?;

    let applied_count = read_applied_migrations(connection)?.len();
    for migration in migrations.iter().skip(applied_count) {
        let transaction = connection.transaction().map_err(map_sqlite_error)?;
        transaction
            .execute_batch(migration.sql)
            .map_err(map_sqlite_error)?;
        transaction
            .execute(
                "INSERT INTO schema_migrations (version, name, applied_at_ms) VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, now_ms],
            )
            .map_err(map_sqlite_error)?;
        transaction
            .pragma_update(None, "user_version", migration.version)
            .map_err(map_sqlite_error)?;
        transaction.commit().map_err(map_sqlite_error)?;
    }

    verify_state(connection, migrations)
}

fn ensure_migration_table(connection: &Connection) -> Result<(), AppError> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (\
                 version INTEGER PRIMARY KEY,\
                 name TEXT NOT NULL,\
                 applied_at_ms INTEGER NOT NULL\
             );",
        )
        .map_err(map_sqlite_error)
}

fn read_applied_migrations(connection: &Connection) -> Result<Vec<(i64, String)>, AppError> {
    let table_exists: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    if table_exists == 0 {
        return Ok(Vec::new());
    }

    let mut statement = connection
        .prepare("SELECT version, name FROM schema_migrations ORDER BY version ASC")
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(map_sqlite_error)?;

    let mut applied = Vec::new();
    for row in rows {
        applied.push(row.map_err(map_sqlite_error)?);
    }
    Ok(applied)
}

fn verify_state(connection: &Connection, migrations: &[Migration]) -> Result<(), AppError> {
    let supported = migrations.last().map_or(0, |migration| migration.version);
    let user_version = current_schema_version(connection)?;

    if user_version > supported {
        return Err(AppError::UnsupportedSchema {
            found: user_version,
            supported,
        });
    }

    let applied = read_applied_migrations(connection)?;
    for (index, (version, name)) in applied.iter().enumerate() {
        let Some(expected) = migrations.get(index) else {
            return Err(AppError::MigrationState(format!(
                "migration record {index} has no matching migration in this build"
            )));
        };
        if *version != expected.version || name != expected.name {
            return Err(AppError::MigrationState(format!(
                "recorded migration {} ({}) does not match expected migration {} ({})",
                version, name, expected.version, expected.name
            )));
        }
    }

    if applied.len() as i64 != user_version {
        return Err(AppError::MigrationState(format!(
            "PRAGMA user_version is {user_version} but {} migration records exist",
            applied.len()
        )));
    }

    Ok(())
}

/// Verify that the core tables created by the initial migration exist.
pub fn verify_expected_tables(connection: &Connection) -> Result<(), AppError> {
    const EXPECTED_TABLES: &[&str] = &[
        "schema_migrations",
        "attributes",
        "competencies",
        "knowledge_items",
        "techniques",
        "assessments",
        "evidence",
        "objectives",
        "projects",
        "engagement_sessions",
        "engagement_session_factors",
        "backup_history",
        "reviews",
        "xp_events",
        "app_settings",
    ];

    for table in EXPECTED_TABLES {
        let found: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get(0),
            )
            .map_err(map_sqlite_error)?;
        if found == 0 {
            return Err(StorageError::Operation {
                message: format!("database is missing expected table {table}"),
            }
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::connection::{configure_connection, open_database};

    fn open_temp() -> (tempfile::TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = open_database(&temp.path().join("test.sqlite3")).expect("open database");
        (temp, connection)
    }

    #[test]
    fn supported_version_matches_last_migration() {
        assert_eq!(
            SUPPORTED_SCHEMA_VERSION,
            MIGRATIONS.last().map_or(0, |migration| migration.version)
        );
    }

    #[test]
    fn failed_migration_rolls_back_and_keeps_previous_schema() {
        const BROKEN: &[Migration] = &[
            Migration {
                version: 1,
                name: "0001_good",
                sql: "CREATE TABLE good (id TEXT PRIMARY KEY NOT NULL);",
            },
            Migration {
                version: 2,
                name: "0002_broken",
                sql: "CREATE TABLE broken (id TEXT PRIMARY KEY NOT NULL);\nCREATE TABLE broken (id TEXT);",
            },
        ];

        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("test.sqlite3")).expect("open database");

        let error = apply_migrations(&mut connection, BROKEN, 1).expect_err("must fail");
        assert!(matches!(
            error,
            AppError::Storage(StorageError::Operation { .. })
        ));

        let version = current_schema_version(&connection).expect("schema version");
        assert_eq!(version, 1, "first migration stays applied");
        let broken_table: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'broken'",
                [],
                |row| row.get(0),
            )
            .expect("count broken table");
        assert_eq!(broken_table, 0, "failed migration rolled back");
    }

    #[test]
    fn inconsistent_migration_names_are_rejected() {
        let (_temp, mut connection) = open_temp();
        apply_pending_migrations(&mut connection, 1).expect("apply migrations");
        connection
            .execute(
                "UPDATE schema_migrations SET name = 'tampered' WHERE version = 1",
                [],
            )
            .expect("tamper record");

        let error = verify_supported_schema(&connection).expect_err("must detect tampering");
        assert!(matches!(error, AppError::MigrationState(_)));
    }

    #[test]
    fn user_version_mismatch_is_rejected() {
        let (_temp, mut connection) = open_temp();
        apply_pending_migrations(&mut connection, 1).expect("apply migrations");
        connection
            .pragma_update(None, "user_version", 0)
            .expect("rewind version");

        let error = verify_supported_schema(&connection).expect_err("must detect mismatch");
        assert!(matches!(error, AppError::MigrationState(_)));
    }

    #[test]
    fn newer_schema_is_refused() {
        let temp = tempfile::tempdir().expect("temp dir");
        let connection = open_database(&temp.path().join("test.sqlite3")).expect("open");
        configure_connection(&connection).expect("configure");
        connection
            .pragma_update(None, "user_version", 99)
            .expect("set version");

        let error = verify_supported_schema(&connection).expect_err("must refuse");
        assert!(matches!(
            error,
            AppError::UnsupportedSchema {
                found: 99,
                supported: SUPPORTED_SCHEMA_VERSION
            }
        ));
    }
}

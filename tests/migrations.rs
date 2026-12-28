mod common;

use common::{NOW_MS, TestDb};
use personal_os::errors::AppError;
use personal_os::storage::connection::run_integrity_check;
use personal_os::storage::migrations::{
    MIGRATIONS, SUPPORTED_SCHEMA_VERSION, apply_pending_migrations, current_schema_version,
    verify_supported_schema,
};
use rusqlite::params;

#[test]
fn applying_migrations_twice_is_idempotent() {
    let mut db = TestDb::new();
    let before = db.count("schema_migrations");

    apply_pending_migrations(db.conn_mut(), NOW_MS + 1).expect("second migration pass");

    assert_eq!(db.count("schema_migrations"), before);
    assert_eq!(
        current_schema_version(db.conn()).expect("schema version"),
        SUPPORTED_SCHEMA_VERSION
    );
}

#[test]
fn recorded_migrations_match_the_compiled_migrations() {
    let db = TestDb::new();
    let recorded: Vec<(i64, String)> = {
        let mut statement = db
            .conn()
            .prepare("SELECT version, name FROM schema_migrations ORDER BY version")
            .expect("prepare");
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("rows")
    };

    let expected: Vec<(i64, String)> = MIGRATIONS
        .iter()
        .map(|migration| (migration.version, migration.name.to_owned()))
        .collect();
    assert_eq!(recorded, expected);
}

#[test]
fn a_newer_database_schema_is_refused() {
    let db = TestDb::new();
    db.conn()
        .pragma_update(None, "user_version", 99)
        .expect("simulate newer database");

    let error = verify_supported_schema(db.conn()).expect_err("must refuse newer schema");
    assert!(matches!(
        error,
        AppError::UnsupportedSchema {
            found: 99,
            supported: SUPPORTED_SCHEMA_VERSION
        }
    ));
}

#[test]
fn foreign_keys_are_enforced() {
    let db = TestDb::new();

    let result = db.conn().execute(
        "INSERT INTO attribute_competencies (attribute_id, competency_id, created_at_ms) \
         VALUES ('missing-attribute', 'missing-competency', ?1)",
        params![NOW_MS],
    );

    assert!(result.is_err(), "foreign key violation must be rejected");
    assert_eq!(db.count("attribute_competencies"), 0);
}

#[test]
fn database_constraints_reject_blank_names_and_level_zero() {
    let db = TestDb::new();
    let blank_name = db.conn().execute(
        "INSERT INTO attributes (id, name, status, created_at_ms, updated_at_ms) \
         VALUES ('a1', '   ', 'active', ?1, ?1)",
        params![NOW_MS],
    );
    assert!(blank_name.is_err(), "blank attribute name must be rejected");

    db.conn()
        .execute(
            "INSERT INTO competencies (id, name, status, created_at_ms, updated_at_ms) \
             VALUES ('c1', 'Test competency', 'active', ?1, ?1)",
            params![NOW_MS],
        )
        .expect("insert competency");

    let level_zero = db.conn().execute(
        "INSERT INTO assessments \
         (id, competency_id, kind, assessment_type, assessed_at_ms, level_awarded, created_at_ms) \
         VALUES ('as1', 'c1', 'demonstrated', 'test', ?1, 0, ?1)",
        params![NOW_MS],
    );
    assert!(level_zero.is_err(), "level 0 must not be storable");

    assert_eq!(db.count("attributes"), 0);
    assert_eq!(db.count("assessments"), 0);
}

#[test]
fn integrity_check_passes_after_migration() {
    let db = TestDb::new();
    run_integrity_check(db.conn()).expect("migrated database is healthy");
}

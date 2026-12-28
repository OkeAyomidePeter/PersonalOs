mod common;

use common::{NOW_MS, TestDb, USER_DOMAIN_TABLES};
use personal_os::domain::settings::{RgbColor, ThemeMode};
use personal_os::storage::migrations::{
    MIGRATIONS, SUPPORTED_SCHEMA_VERSION, current_schema_version, verify_expected_tables,
    verify_supported_schema,
};
use personal_os::storage::repositories::settings_repo;

#[test]
fn fresh_installation_is_migrated_and_contains_no_user_content() {
    let db = TestDb::new();

    assert!(db.dirs.data_dir.is_dir());
    assert!(db.dirs.backups_dir().is_dir());
    assert!(db.dirs.logs_dir().is_dir());
    assert!(db.path().is_file());

    assert_eq!(
        current_schema_version(db.conn()).expect("schema version"),
        SUPPORTED_SCHEMA_VERSION
    );
    verify_supported_schema(db.conn()).expect("supported schema");
    verify_expected_tables(db.conn()).expect("expected tables");

    let loaded = settings_repo::load_or_create(db.conn(), NOW_MS).expect("load settings");
    assert_eq!(loaded.settings.theme_mode, ThemeMode::Dark);
    assert_eq!(loaded.settings.accent, RgbColor::default_accent());
    assert!(loaded.settings.xp_enabled);
    assert!(loaded.warnings.is_empty());

    assert_eq!(db.count("app_settings"), 1);
    assert_eq!(db.count("schema_migrations"), MIGRATIONS.len() as i64);
    assert!(
        db.all_user_domain_tables_are_empty(),
        "a fresh installation must not seed user content"
    );
}

#[test]
fn every_user_domain_table_exists_and_is_empty() {
    let db = TestDb::new();

    for table in USER_DOMAIN_TABLES {
        assert_eq!(db.count(table), 0, "{table} must start empty");
    }
}

#[test]
fn empty_installation_survives_restart_without_seeding_data() {
    let mut db = TestDb::new();
    let created_at = NOW_MS;
    settings_repo::load_or_create(db.conn(), created_at).expect("create settings");

    db.reopen();

    verify_supported_schema(db.conn()).expect("schema remains supported");
    let loaded =
        settings_repo::load_or_create(db.conn(), created_at + 60_000).expect("reload settings");

    assert_eq!(loaded.settings.created_at_ms, created_at);
    assert_eq!(db.count("app_settings"), 1);
    assert_eq!(db.count("schema_migrations"), MIGRATIONS.len() as i64);
    assert!(db.all_user_domain_tables_are_empty());
}

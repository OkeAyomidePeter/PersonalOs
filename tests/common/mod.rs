#![allow(dead_code)]

use std::path::PathBuf;

use personal_os::storage::connection::open_database;
use personal_os::storage::migrations::apply_pending_migrations;
use personal_os::storage::paths::{AppDirs, ensure_app_dirs};
use rusqlite::Connection;
use tempfile::TempDir;

/// Deterministic instant used by Phase 0 integration tests (2026-01-01T00:00:00Z).
pub const NOW_MS: i64 = 1_767_225_600_000;

/// All tables that may only ever contain user-created content.
pub const USER_DOMAIN_TABLES: &[&str] = &[
    "attributes",
    "competencies",
    "attribute_competencies",
    "competency_relations",
    "knowledge_items",
    "knowledge_relations",
    "knowledge_competencies",
    "techniques",
    "technique_competencies",
    "technique_trials",
    "assessments",
    "evidence",
    "assessment_evidence",
    "objectives",
    "objective_competencies",
    "projects",
    "project_competencies",
    "project_knowledge",
    "engagement_sessions",
    "engagement_session_factors",
    "xp_events",
    "reviews",
    "review_competencies",
];

/// A temporary application database created through the real migration path.
pub struct TestDb {
    _temp: TempDir,
    pub dirs: AppDirs,
    connection: Option<Connection>,
}

impl TestDb {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().expect("temporary directory");
        let root = temp.path();
        let dirs = AppDirs {
            data_dir: root.join("data"),
            config_dir: root.join("config"),
            cache_dir: root.join("cache"),
        };
        ensure_app_dirs(&dirs).expect("application directories");

        let mut connection = open_database(&dirs.database_path()).expect("open database");
        apply_pending_migrations(&mut connection, NOW_MS).expect("apply migrations");

        Self {
            _temp: temp,
            dirs,
            connection: Some(connection),
        }
    }

    pub fn path(&self) -> PathBuf {
        self.dirs.database_path()
    }

    pub fn conn(&self) -> &Connection {
        self.connection.as_ref().expect("database is open")
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        self.connection.as_mut().expect("database is open")
    }

    /// Close the current connection and reopen the same database file.
    pub fn reopen(&mut self) {
        self.connection = None;
        let path = self.path();
        self.connection = Some(open_database(&path).expect("reopen database"));
    }

    pub fn count(&self, table: &str) -> i64 {
        self.conn()
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("count rows")
    }

    pub fn all_user_domain_tables_are_empty(&self) -> bool {
        USER_DOMAIN_TABLES
            .iter()
            .all(|table| self.count(table) == 0)
    }
}

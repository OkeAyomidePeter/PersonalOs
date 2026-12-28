use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::settings::{
    AppSettings, DEFAULT_ACCENT_HEX, RgbColor, ThemeMode, default_settings,
};
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

/// Result of loading application settings, including non-fatal correction
/// notices for any persisted value that could not be trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSettings {
    pub settings: AppSettings,
    pub warnings: Vec<String>,
}

/// Insert the singleton settings row when it is absent, then load it. Invalid
/// persisted values fall back to safe defaults without modifying other data.
pub fn load_or_create(connection: &Connection, now_ms: i64) -> Result<LoadedSettings, AppError> {
    let defaults = default_settings(now_ms);
    connection
        .execute(
            "INSERT OR IGNORE INTO app_settings \
             (id, theme_mode, accent_hex, xp_enabled, onboarding_completed, created_at_ms, updated_at_ms) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                defaults.theme_mode.as_db_value(),
                DEFAULT_ACCENT_HEX,
                i64::from(defaults.xp_enabled),
                i64::from(defaults.onboarding_completed),
                defaults.created_at_ms,
                defaults.updated_at_ms
            ],
        )
        .map_err(map_sqlite_error)?;

    let row: Option<(String, String, i64, i64, i64, i64)> = connection
        .query_row(
            "SELECT theme_mode, accent_hex, xp_enabled, onboarding_completed, created_at_ms, updated_at_ms \
             FROM app_settings WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()
        .map_err(map_sqlite_error)?;

    let Some((
        theme_mode,
        accent_hex,
        xp_enabled,
        onboarding_completed,
        created_at_ms,
        updated_at_ms,
    )) = row
    else {
        return Err(AppError::Internal(
            "settings row could not be created or loaded".to_owned(),
        ));
    };

    let mut warnings = Vec::new();

    let theme_mode = match ThemeMode::from_db_value(&theme_mode) {
        Ok(mode) => mode,
        Err(_) => {
            warnings.push(
                "The stored theme setting was not recognised. Dark theme is being used until settings are saved again."
                    .to_owned(),
            );
            ThemeMode::Dark
        }
    };

    let accent = match RgbColor::parse_hex(&accent_hex) {
        Ok(color) => color,
        Err(_) => {
            warnings.push(
                "The stored accent colour was not valid. The default accent is being used until settings are saved again."
                    .to_owned(),
            );
            RgbColor::default_accent()
        }
    };

    let xp_enabled = match xp_enabled {
        0 => false,
        1 => true,
        _ => {
            warnings.push(
                "The stored XP visibility setting was not recognised. XP remains enabled until settings are saved again."
                    .to_owned(),
            );
            true
        }
    };

    Ok(LoadedSettings {
        settings: AppSettings {
            theme_mode,
            accent,
            xp_enabled,
            onboarding_completed: onboarding_completed != 0,
            created_at_ms,
            updated_at_ms,
        },
        warnings,
    })
}

pub fn update_theme(
    connection: &Connection,
    mode: ThemeMode,
    accent_hex: &str,
    updated_at_ms: i64,
) -> Result<(), AppError> {
    let rows = connection
        .execute(
            "UPDATE app_settings SET theme_mode = ?1, accent_hex = ?2, updated_at_ms = ?3 WHERE id = 1",
            params![mode.as_db_value(), accent_hex, updated_at_ms],
        )
        .map_err(map_sqlite_error)?;
    if rows == 0 {
        return Err(AppError::Internal(
            "settings row was missing during theme update".to_owned(),
        ));
    }
    Ok(())
}

pub fn update_xp_enabled(
    connection: &Connection,
    enabled: bool,
    updated_at_ms: i64,
) -> Result<(), AppError> {
    let rows = connection
        .execute(
            "UPDATE app_settings SET xp_enabled = ?1, updated_at_ms = ?2 WHERE id = 1",
            params![i64::from(enabled), updated_at_ms],
        )
        .map_err(map_sqlite_error)?;
    if rows == 0 {
        return Err(AppError::Internal(
            "settings row was missing during XP setting update".to_owned(),
        ));
    }
    Ok(())
}

pub fn update_onboarding_completed(
    connection: &Connection,
    completed: bool,
    updated_at_ms: i64,
) -> Result<(), AppError> {
    let rows = connection
        .execute(
            "UPDATE app_settings SET onboarding_completed = ?1, updated_at_ms = ?2 WHERE id = 1",
            params![i64::from(completed), updated_at_ms],
        )
        .map_err(map_sqlite_error)?;
    if rows == 0 {
        return Err(AppError::Internal(
            "settings row was missing during onboarding setting update".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;

    fn migrated_connection() -> (tempfile::TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("test.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    #[test]
    fn creates_defaults_once() {
        let (_temp, connection) = migrated_connection();

        let first = load_or_create(&connection, 2_000).expect("first load");
        let second = load_or_create(&connection, 3_000).expect("second load");

        assert_eq!(first.settings.theme_mode, ThemeMode::Dark);
        assert_eq!(first.settings.accent, RgbColor::default_accent());
        assert!(first.settings.xp_enabled);
        assert_eq!(first.settings.created_at_ms, 2_000);
        assert_eq!(second.settings.created_at_ms, 2_000);
        assert!(first.warnings.is_empty());
        assert!(second.warnings.is_empty());

        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM app_settings", [], |row| row.get(0))
            .expect("count settings");
        assert_eq!(count, 1);
    }

    #[test]
    fn invalid_persisted_theme_falls_back_without_rewriting() {
        let (_temp, connection) = migrated_connection();
        load_or_create(&connection, 2_000).expect("create defaults");
        connection
            .pragma_update(None, "ignore_check_constraints", true)
            .expect("allow test value");
        connection
            .execute(
                "UPDATE app_settings SET theme_mode = 'solarized' WHERE id = 1",
                [],
            )
            .expect("corrupt theme");

        let loaded = load_or_create(&connection, 3_000).expect("load with fallback");
        assert_eq!(loaded.settings.theme_mode, ThemeMode::Dark);
        assert_eq!(loaded.warnings.len(), 1);

        let stored: String = connection
            .query_row(
                "SELECT theme_mode FROM app_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .expect("stored theme");
        assert_eq!(
            stored, "solarized",
            "loading must not rewrite persisted data"
        );
    }

    #[test]
    fn invalid_persisted_accent_falls_back_without_rewriting() {
        let (_temp, connection) = migrated_connection();
        load_or_create(&connection, 2_000).expect("create defaults");
        connection
            .execute(
                "UPDATE app_settings SET accent_hex = 'blue' WHERE id = 1",
                [],
            )
            .expect("corrupt accent");

        let loaded = load_or_create(&connection, 3_000).expect("load with fallback");
        assert_eq!(loaded.settings.accent, RgbColor::default_accent());
        assert_eq!(loaded.warnings.len(), 1);

        let stored: String = connection
            .query_row(
                "SELECT accent_hex FROM app_settings WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .expect("stored accent");
        assert_eq!(stored, "blue");
    }
}

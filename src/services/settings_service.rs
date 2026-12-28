use rusqlite::Connection;

use crate::domain::settings::{AppSettings, ThemeMode, validate_accent_hex};
use crate::errors::AppError;
use crate::infrastructure::clock::Clock;
use crate::storage::repositories::settings_repo::{self, LoadedSettings};

pub fn load_settings(
    connection: &Connection,
    clock: &dyn Clock,
) -> Result<LoadedSettings, AppError> {
    settings_repo::load_or_create(connection, clock.now_ms())
}

pub fn save_theme(
    connection: &Connection,
    mode: ThemeMode,
    accent_hex: &str,
    clock: &dyn Clock,
) -> Result<AppSettings, AppError> {
    let canonical = validate_accent_hex(accent_hex)?;
    let now = clock.now_ms();
    settings_repo::load_or_create(connection, now)?;
    settings_repo::update_theme(connection, mode, &canonical, now)?;
    Ok(settings_repo::load_or_create(connection, now)?.settings)
}

pub fn set_xp_enabled(
    connection: &Connection,
    enabled: bool,
    clock: &dyn Clock,
) -> Result<AppSettings, AppError> {
    let now = clock.now_ms();
    settings_repo::load_or_create(connection, now)?;
    settings_repo::update_xp_enabled(connection, enabled, now)?;
    Ok(settings_repo::load_or_create(connection, now)?.settings)
}

pub fn set_onboarding_completed(
    connection: &Connection,
    completed: bool,
    clock: &dyn Clock,
) -> Result<AppSettings, AppError> {
    let now = clock.now_ms();
    settings_repo::load_or_create(connection, now)?;
    settings_repo::update_onboarding_completed(connection, completed, now)?;
    Ok(settings_repo::load_or_create(connection, now)?.settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::progression::{XP_REVIEW_CREATED, XpEventDraft};
    use crate::domain::settings::RgbColor;
    use crate::infrastructure::clock::FixedClock;
    use crate::services::progression_service;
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
    fn save_theme_persists_valid_canonical_hex_and_rejects_invalid_hex() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(2_000);

        let initial = load_settings(&connection, &clock).expect("load");
        assert_eq!(initial.settings.theme_mode, ThemeMode::Dark);

        clock.set_millis(3_000);
        let updated =
            save_theme(&connection, ThemeMode::Light, "58a982", &clock).expect("save theme");
        assert_eq!(updated.theme_mode, ThemeMode::Light);
        assert_eq!(updated.accent, RgbColor::new(0x58, 0xA9, 0x82));
        assert_eq!(updated.updated_at_ms, 3_000);

        let err = save_theme(&connection, ThemeMode::Dark, "not-hex", &clock)
            .expect_err("invalid hex rejected");
        assert!(matches!(err, AppError::Validation(_)));

        let reloaded = load_settings(&connection, &clock).expect("reload");
        assert_eq!(reloaded.settings.theme_mode, ThemeMode::Light);
        assert_eq!(reloaded.settings.accent, RgbColor::new(0x58, 0xA9, 0x82));
    }

    #[test]
    fn disabling_xp_preserves_existing_xp_events() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(2_000);
        load_settings(&connection, &clock).expect("load");

        let awarded = progression_service::award_once(
            &connection,
            XpEventDraft {
                event_type: "review_created".to_owned(),
                points: XP_REVIEW_CREATED,
                source_type: "review".to_owned(),
                source_id: "r-1".to_owned(),
                description: "Review created".to_owned(),
            },
            &clock,
        )
        .expect("award");
        assert!(awarded.is_some());

        let disabled = set_xp_enabled(&connection, false, &clock).expect("disable xp");
        assert!(!disabled.xp_enabled);
        assert_eq!(
            progression_service::get_balance(&connection).expect("balance"),
            5
        );

        let skipped = progression_service::award_once(
            &connection,
            XpEventDraft {
                event_type: "review_created".to_owned(),
                points: XP_REVIEW_CREATED,
                source_type: "review".to_owned(),
                source_id: "r-2".to_owned(),
                description: "Review created".to_owned(),
            },
            &clock,
        )
        .expect("no-op when disabled");
        assert!(skipped.is_none());
        assert_eq!(
            progression_service::get_balance(&connection).expect("balance"),
            5
        );
    }
}

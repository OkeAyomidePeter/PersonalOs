use rusqlite::Connection;

use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::progression::{XpEvent, XpEventDraft, calculate_balance, validate_void_reason};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::storage::repositories::{progression_repo, settings_repo};

/// Awards XP once for a source action. Idempotency is enforced by
/// (source_type, source_id, event_type) among non-voided events.
pub fn award_once(
    connection: &Connection,
    draft: XpEventDraft,
    clock: &dyn Clock,
) -> Result<Option<XpEvent>, AppError> {
    let validated = draft.validate()?;
    let settings = settings_repo::load_or_create(connection, clock.now_ms())?.settings;
    if !settings.xp_enabled {
        return Ok(None);
    }
    // Caller may already be in a transaction (e.g. assessment recording).
    // Use plain statements; uniqueness constraint is the final guard.
    if progression_repo::exists_for_source_any(
        connection,
        &validated.source_type,
        &validated.source_id,
        &validated.event_type,
    )? {
        return Ok(None);
    }
    let event = XpEvent {
        id: new_entity_id(),
        event_type: validated.event_type,
        points: validated.points,
        source_type: validated.source_type,
        source_id: validated.source_id,
        description: validated.description,
        created_at_ms: clock.now_ms(),
        is_voided: false,
        void_reason: None,
        voided_at_ms: None,
    };
    match progression_repo::insert(connection, &event) {
        Ok(()) => {}
        Err(AppError::Storage(crate::errors::StorageError::Operation { message }))
            if message.to_lowercase().contains("unique") =>
        {
            return Ok(None);
        }
        Err(err) => return Err(err),
    }
    // Overflow guard on total balance.
    let _ = calculate_balance(&progression_repo::list(connection, i64::MAX, 0)?)?;
    Ok(Some(event))
}

pub fn get_balance(connection: &Connection) -> Result<i64, AppError> {
    progression_repo::balance(connection)
}

pub fn list_events(
    connection: &Connection,
    limit: i64,
    offset: i64,
) -> Result<Vec<XpEvent>, AppError> {
    let limit = limit.clamp(1, 500);
    let offset = offset.max(0);
    progression_repo::list(connection, limit, offset)
}

pub fn void_event(
    connection: &Connection,
    id: EntityId,
    reason: &str,
    clock: &dyn Clock,
) -> Result<XpEvent, AppError> {
    let reason = validate_void_reason(reason)?;
    let event = progression_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "xp event",
        id: id.to_string(),
    })?;
    if event.is_voided {
        return Err(ValidationError::Conflict {
            message: "This XP event is already voided.".to_owned(),
        }
        .into());
    }
    let changed = progression_repo::void_event(connection, id, &reason, clock.now_ms())?;
    if !changed {
        return Err(ValidationError::Conflict {
            message: "This XP event is already voided.".to_owned(),
        }
        .into());
    }
    progression_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "xp event",
        id: id.to_string(),
    })
}

pub fn list_recent_events(
    connection: &rusqlite::Connection,
    limit: i64,
) -> Result<Vec<crate::domain::progression::XpEvent>, crate::errors::AppError> {
    crate::storage::repositories::progression_repo::list(connection, limit, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::clock::FixedClock;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use tempfile::TempDir;

    fn db() -> (TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp");
        let mut conn = open_database(&temp.path().join("t.db")).expect("open");
        apply_pending_migrations(&mut conn, 1000).expect("migrate");
        (temp, conn)
    }

    fn draft(source_id: &str) -> XpEventDraft {
        XpEventDraft {
            event_type: "demonstrated_assessment_recorded".into(),
            points: 15,
            source_type: "assessment".into(),
            source_id: source_id.into(),
            description: "Demonstrated assessment recorded".into(),
        }
    }

    #[test]
    fn awards_once_and_is_idempotent() {
        let (_t, conn) = db();
        let clock = FixedClock::from_millis(1000);
        let first = award_once(&conn, draft("a1"), &clock).unwrap();
        assert!(first.is_some());
        let second = award_once(&conn, draft("a1"), &clock).unwrap();
        assert!(second.is_none());
        assert_eq!(get_balance(&conn).unwrap(), 15);
    }

    #[test]
    fn disabled_xp_prevents_new_awards() {
        let (_t, conn) = db();
        let clock = FixedClock::from_millis(1000);
        crate::storage::repositories::settings_repo::load_or_create(&conn, 1000).unwrap();
        conn.execute("UPDATE app_settings SET xp_enabled = 0 WHERE id = 1", [])
            .unwrap();
        let awarded = award_once(&conn, draft("a1"), &clock).unwrap();
        assert!(awarded.is_none());
        assert_eq!(get_balance(&conn).unwrap(), 0);
    }

    #[test]
    fn void_excludes_from_balance() {
        let (_t, conn) = db();
        let clock = FixedClock::from_millis(1000);
        let event = award_once(&conn, draft("a1"), &clock).unwrap().unwrap();
        assert_eq!(get_balance(&conn).unwrap(), 15);
        void_event(&conn, event.id, "mistake", &clock).unwrap();
        assert_eq!(get_balance(&conn).unwrap(), 0);
    }
}

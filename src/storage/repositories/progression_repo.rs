use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::ids::EntityId;
use crate::domain::progression::XpEvent;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, event: &XpEvent) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO xp_events (id, event_type, points, source_type, source_id, description, created_at_ms, is_voided, void_reason, voided_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                entity_id_to_db(event.id),
                event.event_type,
                event.points,
                event.source_type,
                event.source_id,
                event.description,
                event.created_at_ms,
                if event.is_voided { 1 } else { 0 },
                event.void_reason,
                event.voided_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn exists_for_source(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
    event_type: &str,
) -> Result<bool, AppError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM xp_events WHERE source_type = ?1 AND source_id = ?2 AND event_type = ?3 AND is_voided = 0",
            params![source_type, source_id, event_type],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

/// Includes voided rows because schema enforces uniqueness on (source_type,source_id,event_type).
pub fn exists_for_source_any(
    connection: &Connection,
    source_type: &str,
    source_id: &str,
    event_type: &str,
) -> Result<bool, AppError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM xp_events WHERE source_type = ?1 AND source_id = ?2 AND event_type = ?3",
            params![source_type, source_id, event_type],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

pub fn list(connection: &Connection, limit: i64, offset: i64) -> Result<Vec<XpEvent>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT id, event_type, points, source_type, source_id, description, created_at_ms, is_voided, void_reason, voided_at_ms \
             FROM xp_events ORDER BY created_at_ms DESC, id DESC LIMIT ?1 OFFSET ?2",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![limit, offset], map_event)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<XpEvent>, AppError> {
    connection
        .query_row(
            "SELECT id, event_type, points, source_type, source_id, description, created_at_ms, is_voided, void_reason, voided_at_ms FROM xp_events WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_event,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn void_event(
    connection: &Connection,
    id: EntityId,
    reason: &str,
    voided_at_ms: i64,
) -> Result<bool, AppError> {
    let changed = connection
        .execute(
            "UPDATE xp_events SET is_voided = 1, void_reason = ?2, voided_at_ms = ?3 WHERE id = ?1 AND is_voided = 0",
            params![entity_id_to_db(id), reason, voided_at_ms],
        )
        .map_err(map_sqlite_error)?;
    Ok(changed > 0)
}

pub fn balance(connection: &Connection) -> Result<i64, AppError> {
    let total: Option<i64> = connection
        .query_row(
            "SELECT COALESCE(SUM(points), 0) FROM xp_events WHERE is_voided = 0",
            [],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(total.unwrap_or(0))
}

fn map_event(row: &rusqlite::Row<'_>) -> Result<XpEvent, rusqlite::Error> {
    let id: String = row.get(0)?;
    let is_voided: i64 = row.get(7)?;
    Ok(XpEvent {
        id: parse_entity_id(&id, "xp event").map_err(to_sql_error)?,
        event_type: row.get(1)?,
        points: row.get(2)?,
        source_type: row.get(3)?,
        source_id: row.get(4)?,
        description: row.get(5)?,
        created_at_ms: row.get(6)?,
        is_voided: is_voided != 0,
        void_reason: row.get(8)?,
        voided_at_ms: row.get(9)?,
    })
}

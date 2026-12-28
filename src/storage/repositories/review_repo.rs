use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::ids::EntityId;
use crate::domain::review::Review;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, r: &Review) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO reviews (id,title,review_type,review_date,body_md,created_at_ms,updated_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                entity_id_to_db(r.id),
                r.title,
                r.review_type,
                r.review_date,
                r.body_md,
                r.created_at_ms,
                r.updated_at_ms
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}
pub fn update(connection: &Connection, r: &Review) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE reviews SET title=?2,review_type=?3,review_date=?4,body_md=?5,updated_at_ms=?6 WHERE id=?1",
            params![
                entity_id_to_db(r.id),
                r.title,
                r.review_type,
                r.review_date,
                r.body_md,
                r.updated_at_ms
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "review",
            id: r.id.to_string(),
        });
    }
    Ok(())
}
pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Review>, AppError> {
    connection
        .query_row(
            "SELECT id,title,review_type,review_date,body_md,created_at_ms,updated_at_ms FROM reviews WHERE id=?1",
            params![entity_id_to_db(id)],
            map,
        )
        .optional()
        .map_err(map_sqlite_error)
}
pub fn list(connection: &Connection) -> Result<Vec<Review>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT id,title,review_type,review_date,body_md,created_at_ms,updated_at_ms FROM reviews ORDER BY review_date DESC, created_at_ms DESC, id DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt.query_map([], map).map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Review>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT r.id, r.review_type, r.title, r.period_start, r.period_end, r.body_md, r.created_at_ms, r.updated_at_ms \
             FROM reviews r \
             JOIN review_competencies rc ON rc.review_id = r.id \
             WHERE rc.competency_id = ?1 \
             ORDER BY r.period_end DESC, r.created_at_ms DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(competency_id)], map)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn link_competency(
    connection: &Connection,
    review_id: EntityId,
    competency_id: EntityId,
    _now: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO review_competencies (review_id, competency_id) VALUES (?1,?2)",
            params![entity_id_to_db(review_id), entity_id_to_db(competency_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_competency(
    connection: &Connection,
    review_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM review_competencies WHERE review_id=?1 AND competency_id=?2",
            params![entity_id_to_db(review_id), entity_id_to_db(competency_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn list_competency_ids(
    connection: &Connection,
    review_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT competency_id FROM review_competencies WHERE review_id=?1 ORDER BY competency_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(review_id)], |row| {
            let v: String = row.get(0)?;
            parse_entity_id(&v, "competency").map_err(to_sql_error)
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

fn map(row: &rusqlite::Row<'_>) -> Result<Review, rusqlite::Error> {
    let id: String = row.get(0)?;
    Ok(Review {
        id: parse_entity_id(&id, "review").map_err(to_sql_error)?,
        title: row.get(1)?,
        review_type: row.get(2)?,
        review_date: row.get(3)?,
        body_md: row.get(4)?,
        created_at_ms: row.get(5)?,
        updated_at_ms: row.get(6)?,
    })
}

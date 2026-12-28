use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::ids::EntityId;
use crate::domain::objective::{Objective, ObjectiveStatus};
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, o: &Objective) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO objectives (id,title,description,status,start_date,target_date,completed_at_ms,created_at_ms,updated_at_ms,archived_at_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                entity_id_to_db(o.id),
                o.title,
                o.description,
                o.status.as_db_value(),
                o.start_date,
                o.target_date,
                o.completed_at_ms,
                o.created_at_ms,
                o.updated_at_ms,
                o.archived_at_ms
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}
pub fn update(connection: &Connection, o: &Objective) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE objectives SET title=?2,description=?3,status=?4,start_date=?5,target_date=?6,completed_at_ms=?7,updated_at_ms=?8,archived_at_ms=?9 WHERE id=?1",
            params![
                entity_id_to_db(o.id),
                o.title,
                o.description,
                o.status.as_db_value(),
                o.start_date,
                o.target_date,
                o.completed_at_ms,
                o.updated_at_ms,
                o.archived_at_ms
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "objective",
            id: o.id.to_string(),
        });
    }
    Ok(())
}
pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Objective>, AppError> {
    connection
        .query_row(
            "SELECT id,title,description,status,start_date,target_date,completed_at_ms,created_at_ms,updated_at_ms,archived_at_ms FROM objectives WHERE id=?1",
            params![entity_id_to_db(id)],
            map,
        )
        .optional()
        .map_err(map_sqlite_error)
}
pub fn list(connection: &Connection) -> Result<Vec<Objective>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT id,title,description,status,start_date,target_date,completed_at_ms,created_at_ms,updated_at_ms,archived_at_ms FROM objectives ORDER BY updated_at_ms DESC, id DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt.query_map([], map).map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn link_competency(
    connection: &Connection,
    objective_id: EntityId,
    competency_id: EntityId,
    now: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO objective_competencies (objective_id, competency_id, created_at_ms) VALUES (?1,?2,?3)",
            params![entity_id_to_db(objective_id), entity_id_to_db(competency_id), now],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_competency(
    connection: &Connection,
    objective_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM objective_competencies WHERE objective_id=?1 AND competency_id=?2",
            params![
                entity_id_to_db(objective_id),
                entity_id_to_db(competency_id)
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn list_competency_ids(
    connection: &Connection,
    objective_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT competency_id FROM objective_competencies WHERE objective_id=?1 ORDER BY competency_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(objective_id)], |row| {
            let v: String = row.get(0)?;
            parse_entity_id(&v, "competency").map_err(to_sql_error)
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Objective>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT o.id, o.title, o.description, o.status, o.start_date, o.target_date, \
                    o.completed_at_ms, o.created_at_ms, o.updated_at_ms, o.archived_at_ms \
             FROM objectives o \
             JOIN objective_competencies oc ON oc.objective_id = o.id \
             WHERE oc.competency_id = ?1 \
             ORDER BY o.updated_at_ms DESC, o.title COLLATE NOCASE ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(competency_id)], map)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

fn map(row: &rusqlite::Row<'_>) -> Result<Objective, rusqlite::Error> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(Objective {
        id: parse_entity_id(&id, "objective").map_err(to_sql_error)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: ObjectiveStatus::from_db_value(&status)
            .map_err(|e| to_sql_error(crate::errors::AppError::DataFormat(e)))?,
        start_date: row.get(4)?,
        target_date: row.get(5)?,
        completed_at_ms: row.get(6)?,
        created_at_ms: row.get(7)?,
        updated_at_ms: row.get(8)?,
        archived_at_ms: row.get(9)?,
    })
}

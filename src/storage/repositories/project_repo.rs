use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::ids::EntityId;
use crate::domain::project::{Project, ProjectStatus};
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, project: &Project) -> Result<(), AppError> {
    connection.execute(
        "INSERT INTO projects (id,title,description,status,start_date,target_date,completed_at_ms,notes_md,created_at_ms,updated_at_ms,archived_at_ms)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![entity_id_to_db(project.id), project.title, project.description, project.status.as_db_value(), project.start_date, project.target_date, project.completed_at_ms, project.notes_md, project.created_at_ms, project.updated_at_ms, project.archived_at_ms],
    ).map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, project: &Project) -> Result<(), AppError> {
    let changed = connection.execute(
        "UPDATE projects SET title=?2,description=?3,status=?4,start_date=?5,target_date=?6,completed_at_ms=?7,notes_md=?8,updated_at_ms=?9,archived_at_ms=?10 WHERE id=?1",
        params![entity_id_to_db(project.id), project.title, project.description, project.status.as_db_value(), project.start_date, project.target_date, project.completed_at_ms, project.notes_md, project.updated_at_ms, project.archived_at_ms],
    ).map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "project",
            id: project.id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Project>, AppError> {
    connection.query_row(
        "SELECT id,title,description,status,start_date,target_date,completed_at_ms,notes_md,created_at_ms,updated_at_ms,archived_at_ms FROM projects WHERE id=?1",
        params![entity_id_to_db(id)], map_project,
    ).optional().map_err(map_sqlite_error)
}

pub fn list(connection: &Connection) -> Result<Vec<Project>, AppError> {
    let mut stmt = connection.prepare("SELECT id,title,description,status,start_date,target_date,completed_at_ms,notes_md,created_at_ms,updated_at_ms,archived_at_ms FROM projects ORDER BY updated_at_ms DESC, id DESC").map_err(map_sqlite_error)?;
    let rows = stmt.query_map([], map_project).map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn link_competency(
    connection: &Connection,
    project_id: EntityId,
    competency_id: EntityId,
    now: i64,
) -> Result<(), AppError> {
    connection.execute("INSERT OR IGNORE INTO project_competencies (project_id, competency_id, created_at_ms) VALUES (?1,?2,?3)", params![entity_id_to_db(project_id), entity_id_to_db(competency_id), now]).map_err(map_sqlite_error)?;
    Ok(())
}
pub fn link_knowledge(
    connection: &Connection,
    project_id: EntityId,
    knowledge_id: EntityId,
    now: i64,
) -> Result<(), AppError> {
    connection.execute("INSERT OR IGNORE INTO project_knowledge (project_id, knowledge_id, created_at_ms) VALUES (?1,?2,?3)", params![entity_id_to_db(project_id), entity_id_to_db(knowledge_id), now]).map_err(map_sqlite_error)?;
    Ok(())
}
pub fn list_competency_ids(
    connection: &Connection,
    project_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut stmt = connection.prepare("SELECT competency_id FROM project_competencies WHERE project_id=?1 ORDER BY competency_id").map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(project_id)], |row| {
            let v: String = row.get(0)?;
            parse_entity_id(&v, "competency").map_err(to_sql_error)
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}
pub fn list_knowledge_ids(
    connection: &Connection,
    project_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT knowledge_id FROM project_knowledge WHERE project_id=?1 ORDER BY knowledge_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(project_id)], |row| {
            let v: String = row.get(0)?;
            parse_entity_id(&v, "knowledge").map_err(to_sql_error)
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Project>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT p.id, p.title, p.description, p.status, p.start_date, p.target_date, \
                    p.completed_at_ms, p.notes_md, p.created_at_ms, p.updated_at_ms, p.archived_at_ms \
             FROM projects p \
             JOIN project_competencies pc ON pc.project_id = p.id \
             WHERE pc.competency_id = ?1 \
             ORDER BY p.updated_at_ms DESC, p.title COLLATE NOCASE ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(competency_id)], map_project)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_for_knowledge(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<Vec<Project>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT p.id, p.title, p.description, p.status, p.start_date, p.target_date, \
                    p.completed_at_ms, p.notes_md, p.created_at_ms, p.updated_at_ms, p.archived_at_ms \
             FROM projects p \
             JOIN project_knowledge pk ON pk.project_id = p.id \
             WHERE pk.knowledge_item_id = ?1 \
             ORDER BY p.updated_at_ms DESC, p.title COLLATE NOCASE ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(knowledge_id)], map_project)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

fn map_project(row: &rusqlite::Row<'_>) -> Result<Project, rusqlite::Error> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(Project {
        id: parse_entity_id(&id, "project").map_err(to_sql_error)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: ProjectStatus::from_db_value(&status)
            .map_err(|e| to_sql_error(crate::errors::AppError::DataFormat(e)))?,
        start_date: row.get(4)?,
        target_date: row.get(5)?,
        completed_at_ms: row.get(6)?,
        notes_md: row.get(7)?,
        created_at_ms: row.get(8)?,
        updated_at_ms: row.get(9)?,
        archived_at_ms: row.get(10)?,
    })
}

pub fn unlink_competency(
    connection: &Connection,
    project_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM project_competencies WHERE project_id=?1 AND competency_id=?2",
            params![entity_id_to_db(project_id), entity_id_to_db(competency_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_knowledge(
    connection: &Connection,
    project_id: EntityId,
    knowledge_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM project_knowledge WHERE project_id=?1 AND knowledge_id=?2",
            params![entity_id_to_db(project_id), entity_id_to_db(knowledge_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

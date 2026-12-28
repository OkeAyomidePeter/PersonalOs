use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::evidence::{Evidence, EvidenceType};
use crate::domain::ids::EntityId;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, evidence: &Evidence) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO evidence \
             (id, title, evidence_type, description, text_content, external_uri, local_file_path, captured_at_ms, created_at_ms, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                entity_id_to_db(evidence.id),
                evidence.title,
                evidence.evidence_type.as_db_value(),
                evidence.description,
                evidence.text_content,
                evidence.external_uri,
                evidence.local_file_path,
                evidence.captured_at_ms,
                evidence.created_at_ms,
                evidence.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, evidence: &Evidence) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE evidence SET title=?2, evidence_type=?3, description=?4, text_content=?5, external_uri=?6, local_file_path=?7, captured_at_ms=?8, updated_at_ms=?9 WHERE id=?1",
            params![
                entity_id_to_db(evidence.id),
                evidence.title,
                evidence.evidence_type.as_db_value(),
                evidence.description,
                evidence.text_content,
                evidence.external_uri,
                evidence.local_file_path,
                evidence.captured_at_ms,
                evidence.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "evidence",
            id: evidence.id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Evidence>, AppError> {
    connection
        .query_row(
            "SELECT id, title, evidence_type, description, text_content, external_uri, local_file_path, captured_at_ms, created_at_ms, updated_at_ms FROM evidence WHERE id=?1",
            params![entity_id_to_db(id)],
            map_evidence,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list(connection: &Connection) -> Result<Vec<Evidence>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT id, title, evidence_type, description, text_content, external_uri, local_file_path, captured_at_ms, created_at_ms, updated_at_ms \
             FROM evidence ORDER BY updated_at_ms DESC, id DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map([], map_evidence)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn count_assessment_links(
    connection: &Connection,
    evidence_id: EntityId,
) -> Result<i64, AppError> {
    connection
        .query_row(
            "SELECT COUNT(*) FROM assessment_evidence WHERE evidence_id = ?1",
            params![entity_id_to_db(evidence_id)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)
}

pub fn delete_unlinked(connection: &Connection, id: EntityId) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "DELETE FROM evidence WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM assessment_evidence WHERE evidence_id = ?1)",
            params![entity_id_to_db(id)],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        let exists = find_by_id(connection, id)?.is_some();
        if exists {
            return Err(AppError::Validation(
                crate::errors::ValidationError::Conflict {
                    message: "This evidence is linked to an assessment. Unlink it before deleting."
                        .to_owned(),
                },
            ));
        }
        return Err(AppError::NotFound {
            entity: "evidence",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn link_assessment(
    connection: &Connection,
    assessment_id: EntityId,
    evidence_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO assessment_evidence (assessment_id, evidence_id) VALUES (?1, ?2)",
            params![entity_id_to_db(assessment_id), entity_id_to_db(evidence_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_assessment(
    connection: &Connection,
    assessment_id: EntityId,
    evidence_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM assessment_evidence WHERE assessment_id = ?1 AND evidence_id = ?2",
            params![entity_id_to_db(assessment_id), entity_id_to_db(evidence_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn list_for_assessment(
    connection: &Connection,
    assessment_id: EntityId,
) -> Result<Vec<Evidence>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT e.id, e.title, e.evidence_type, e.description, e.text_content, e.external_uri, e.local_file_path, e.captured_at_ms, e.created_at_ms, e.updated_at_ms \
             FROM evidence e JOIN assessment_evidence ae ON ae.evidence_id = e.id \
             WHERE ae.assessment_id = ?1 ORDER BY e.updated_at_ms DESC, e.id DESC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(assessment_id)], map_evidence)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_assessment_ids_for_evidence(
    connection: &Connection,
    evidence_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT assessment_id FROM assessment_evidence WHERE evidence_id = ?1 ORDER BY assessment_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(evidence_id)], |row| {
            let raw: String = row.get(0)?;
            parse_entity_id(&raw, "assessment").map_err(to_sql_error)
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

fn map_evidence(row: &rusqlite::Row<'_>) -> Result<Evidence, rusqlite::Error> {
    let id: String = row.get(0)?;
    let evidence_type: String = row.get(2)?;
    Ok(Evidence {
        id: parse_entity_id(&id, "evidence").map_err(to_sql_error)?,
        title: row.get(1)?,
        evidence_type: EvidenceType::from_db_value(&evidence_type)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        description: row.get(3)?,
        text_content: row.get(4)?,
        external_uri: row.get(5)?,
        local_file_path: row.get(6)?,
        captured_at_ms: row.get(7)?,
        created_at_ms: row.get(8)?,
        updated_at_ms: row.get(9)?,
    })
}

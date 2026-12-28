use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::assessment::{Assessment, AssessmentKind, AssessmentLevelInput, Confidence};
use crate::domain::competency::CompetencyLevel;
use crate::domain::ids::EntityId;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, assessment: &Assessment) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO assessments \
             (id, competency_id, kind, assessment_type, assessed_at_ms, level_awarded, confidence, \
              summary, rubric_snapshot_json, is_voided, void_reason, voided_at_ms, created_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                entity_id_to_db(assessment.id),
                entity_id_to_db(assessment.competency_id),
                assessment.kind.as_db_value(),
                assessment.assessment_type,
                assessment.assessed_at_ms,
                i64::from(assessment.level_awarded.get()),
                assessment.confidence.map(|value| i64::from(value.get())),
                assessment.summary,
                assessment.rubric_snapshot_json,
                if assessment.is_voided { 1 } else { 0 },
                assessment.void_reason,
                assessment.voided_at_ms,
                assessment.created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Assessment>, AppError> {
    connection
        .query_row(
            "SELECT id, competency_id, kind, assessment_type, assessed_at_ms, level_awarded, confidence, \
                    summary, rubric_snapshot_json, is_voided, void_reason, voided_at_ms, created_at_ms \
             FROM assessments WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_assessment,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
    include_voided: bool,
) -> Result<Vec<Assessment>, AppError> {
    let sql = format!(
        "SELECT id, competency_id, kind, assessment_type, assessed_at_ms, level_awarded, confidence, \
                summary, rubric_snapshot_json, is_voided, void_reason, voided_at_ms, created_at_ms \
         FROM assessments WHERE competency_id = ?1 {} \
         ORDER BY assessed_at_ms DESC, created_at_ms DESC, id DESC",
        if include_voided {
            ""
        } else {
            "AND is_voided = 0"
        }
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(competency_id)], map_assessment)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn void_assessment(
    connection: &Connection,
    id: EntityId,
    reason: &str,
    voided_at_ms: i64,
) -> Result<bool, AppError> {
    let changed = connection
        .execute(
            "UPDATE assessments SET is_voided = 1, void_reason = ?2, voided_at_ms = ?3 \
             WHERE id = ?1 AND is_voided = 0",
            params![entity_id_to_db(id), reason, voided_at_ms],
        )
        .map_err(map_sqlite_error)?;
    Ok(changed > 0)
}

pub fn level_inputs_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<AssessmentLevelInput>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT id, kind, is_voided, level_awarded, assessed_at_ms, created_at_ms \
             FROM assessments WHERE competency_id = ?1",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(competency_id)], |row| {
            let id: String = row.get(0)?;
            let kind: String = row.get(1)?;
            let is_voided: i64 = row.get(2)?;
            let level: i64 = row.get(3)?;
            Ok(AssessmentLevelInput {
                id: parse_entity_id(&id, "assessment").map_err(to_sql_error)?,
                kind: AssessmentKind::from_db_value(&kind)
                    .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
                is_voided: is_voided != 0,
                level_awarded: CompetencyLevel::new(u8::try_from(level).unwrap_or(0))
                    .map_err(|error| to_sql_error(crate::errors::AppError::Validation(error)))?,
                assessed_at_ms: row.get(4)?,
                created_at_ms: row.get(5)?,
            })
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

fn map_assessment(row: &rusqlite::Row<'_>) -> Result<Assessment, rusqlite::Error> {
    let id: String = row.get(0)?;
    let competency_id: String = row.get(1)?;
    let kind: String = row.get(2)?;
    let level: i64 = row.get(5)?;
    let confidence: Option<i64> = row.get(6)?;
    let is_voided: i64 = row.get(9)?;
    Ok(Assessment {
        id: parse_entity_id(&id, "assessment").map_err(to_sql_error)?,
        competency_id: parse_entity_id(&competency_id, "competency").map_err(to_sql_error)?,
        kind: AssessmentKind::from_db_value(&kind)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        assessment_type: row.get(3)?,
        assessed_at_ms: row.get(4)?,
        level_awarded: CompetencyLevel::new(u8::try_from(level).unwrap_or(0))
            .map_err(|error| to_sql_error(crate::errors::AppError::Validation(error)))?,
        confidence: confidence
            .map(|value| {
                Confidence::new(u8::try_from(value).unwrap_or(0))
                    .map_err(|error| to_sql_error(crate::errors::AppError::Validation(error)))
            })
            .transpose()?,
        summary: row.get(7)?,
        rubric_snapshot_json: row.get(8)?,
        is_voided: is_voided != 0,
        void_reason: row.get(10)?,
        voided_at_ms: row.get(11)?,
        created_at_ms: row.get(12)?,
    })
}

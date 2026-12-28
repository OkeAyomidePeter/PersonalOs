use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::engagement::{
    EngagementFactor, EngagementSession, EngagementStatus, FactorFeedback, FactorStats,
    SessionFactor,
};
use crate::domain::ids::EntityId;
use crate::errors::{AppError, ValidationError};
use crate::storage::connection::map_sqlite_error;
use crate::storage::repositories::{entity_id_to_db, parse_entity_id};

pub fn insert_session(
    connection: &Connection,
    session: &EngagementSession,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO engagement_sessions \
             (id, task_label, objective_id, competency_id, status, planned_duration_minutes, \
              started_at_ms, ended_at_ms, actual_duration_seconds, outcome_notes, created_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                entity_id_to_db(session.id),
                session.task_label,
                session.objective_id.map(entity_id_to_db),
                session.competency_id.map(entity_id_to_db),
                session.status.as_db_value(),
                session.planned_duration_minutes.map(i64::from),
                session.started_at_ms,
                session.ended_at_ms,
                session.actual_duration_seconds,
                session.outcome_notes,
                session.created_at_ms,
            ],
        )
        .map_err(|err| {
            if let rusqlite::Error::SqliteFailure(sqlite_err, _) = &err
                && sqlite_err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
            {
                return AppError::Validation(ValidationError::Conflict {
                    message:
                        "An engagement session is already active. Finish or interrupt it first."
                            .to_owned(),
                });
            }
            map_sqlite_error(err)
        })?;

    for factor in &session.factors {
        connection
            .execute(
                "INSERT INTO engagement_session_factors \
                 (session_id, factor_key, intervention, helpfulness) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    entity_id_to_db(session.id),
                    factor.factor.as_db_value(),
                    factor.intervention,
                    factor.helpfulness.map(i64::from),
                ],
            )
            .map_err(map_sqlite_error)?;
    }

    Ok(())
}

pub fn find_active_session(connection: &Connection) -> Result<Option<EngagementSession>, AppError> {
    let id_raw: Option<String> = connection
        .query_row(
            "SELECT id FROM engagement_sessions WHERE status = 'active' LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_sqlite_error)?;
    let Some(id_raw) = id_raw else {
        return Ok(None);
    };
    let id = parse_entity_id(&id_raw, "engagement_session")?;
    find_by_id(connection, id)
}

pub fn find_by_id(
    connection: &Connection,
    id: EntityId,
) -> Result<Option<EngagementSession>, AppError> {
    let row: Option<SessionRow> = connection
        .query_row(
            "SELECT id, task_label, objective_id, competency_id, status, planned_duration_minutes, \
                    started_at_ms, ended_at_ms, actual_duration_seconds, outcome_notes, created_at_ms \
             FROM engagement_sessions WHERE id = ?1",
            [entity_id_to_db(id)],
            read_session_row,
        )
        .optional()
        .map_err(map_sqlite_error)?;

    let Some(row) = row else {
        return Ok(None);
    };
    let factors = load_factors(connection, id)?;
    Ok(Some(map_session_row(row, factors)?))
}

pub fn finish_session(
    connection: &Connection,
    id: EntityId,
    status: EngagementStatus,
    ended_at_ms: i64,
    actual_duration_seconds: i64,
    outcome_notes: Option<&str>,
    feedback: &[FactorFeedback],
) -> Result<(), AppError> {
    let updated = connection
        .execute(
            "UPDATE engagement_sessions \
             SET status = ?2, ended_at_ms = ?3, actual_duration_seconds = ?4, outcome_notes = ?5 \
             WHERE id = ?1 AND status = 'active'",
            params![
                entity_id_to_db(id),
                status.as_db_value(),
                ended_at_ms,
                actual_duration_seconds,
                outcome_notes,
            ],
        )
        .map_err(map_sqlite_error)?;

    if updated == 0 {
        return Err(AppError::Validation(ValidationError::Conflict {
            message: "Session is not active or no longer exists.".to_owned(),
        }));
    }

    for item in feedback {
        if let Some(rating) = item.helpfulness {
            connection
                .execute(
                    "UPDATE engagement_session_factors \
                     SET helpfulness = ?3 \
                     WHERE session_id = ?1 AND factor_key = ?2",
                    params![
                        entity_id_to_db(id),
                        item.factor.as_db_value(),
                        i64::from(rating),
                    ],
                )
                .map_err(map_sqlite_error)?;
        }
    }

    Ok(())
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<EngagementSession>, AppError> {
    list_by_column(connection, "competency_id", competency_id)
}

pub fn list_for_objective(
    connection: &Connection,
    objective_id: EntityId,
) -> Result<Vec<EngagementSession>, AppError> {
    list_by_column(connection, "objective_id", objective_id)
}

fn list_by_column(
    connection: &Connection,
    column: &str,
    target_id: EntityId,
) -> Result<Vec<EngagementSession>, AppError> {
    let sql = format!(
        "SELECT id, task_label, objective_id, competency_id, status, planned_duration_minutes, \
                started_at_ms, ended_at_ms, actual_duration_seconds, outcome_notes, created_at_ms \
         FROM engagement_sessions \
         WHERE {column} = ?1 \
         ORDER BY started_at_ms DESC, created_at_ms DESC \
         LIMIT 50"
    );
    let mut stmt = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![entity_id_to_db(target_id)], read_session_row)
        .map_err(map_sqlite_error)?;
    let mut sessions = Vec::new();
    for row in rows {
        let parsed = row.map_err(map_sqlite_error)?;
        let id = parse_entity_id(&parsed.id, "engagement_session")?;
        let factors = load_factors(connection, id)?;
        sessions.push(map_session_row(parsed, factors)?);
    }
    Ok(sessions)
}

pub fn list_sessions(
    connection: &Connection,
    status_filter: Option<EngagementStatus>,
    limit: usize,
    offset: usize,
) -> Result<Vec<EngagementSession>, AppError> {
    let limit_i64 = i64::try_from(limit.min(200)).unwrap_or(200);
    let offset_i64 = i64::try_from(offset).unwrap_or(0);
    let mut sessions = Vec::new();

    if let Some(status) = status_filter {
        let mut stmt = connection
            .prepare(
                "SELECT id, task_label, objective_id, competency_id, status, planned_duration_minutes, \
                        started_at_ms, ended_at_ms, actual_duration_seconds, outcome_notes, created_at_ms \
                 FROM engagement_sessions \
                 WHERE status = ?1 \
                 ORDER BY started_at_ms DESC, created_at_ms DESC \
                 LIMIT ?2 OFFSET ?3",
            )
            .map_err(map_sqlite_error)?;
        let rows = stmt
            .query_map(
                params![status.as_db_value(), limit_i64, offset_i64],
                read_session_row,
            )
            .map_err(map_sqlite_error)?;
        for row in rows {
            let parsed = row.map_err(map_sqlite_error)?;
            let id = parse_entity_id(&parsed.id, "engagement_session")?;
            let factors = load_factors(connection, id)?;
            sessions.push(map_session_row(parsed, factors)?);
        }
    } else {
        let mut stmt = connection
            .prepare(
                "SELECT id, task_label, objective_id, competency_id, status, planned_duration_minutes, \
                        started_at_ms, ended_at_ms, actual_duration_seconds, outcome_notes, created_at_ms \
                 FROM engagement_sessions \
                 ORDER BY started_at_ms DESC, created_at_ms DESC \
                 LIMIT ?1 OFFSET ?2",
            )
            .map_err(map_sqlite_error)?;
        let rows = stmt
            .query_map(params![limit_i64, offset_i64], read_session_row)
            .map_err(map_sqlite_error)?;
        for row in rows {
            let parsed = row.map_err(map_sqlite_error)?;
            let id = parse_entity_id(&parsed.id, "engagement_session")?;
            let factors = load_factors(connection, id)?;
            sessions.push(map_session_row(parsed, factors)?);
        }
    }

    Ok(sessions)
}

pub fn factor_statistics(
    connection: &Connection,
    minimum_samples: u64,
) -> Result<Vec<FactorStats>, AppError> {
    let mut stats = Vec::with_capacity(EngagementFactor::ALL.len());
    for factor in EngagementFactor::ALL {
        let (selected_count, rated_count, avg_opt): (i64, i64, Option<f64>) = connection
            .query_row(
                "SELECT COUNT(*), COUNT(helpfulness), AVG(helpfulness) \
                 FROM engagement_session_factors \
                 WHERE factor_key = ?1",
                [factor.as_db_value()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .map_err(map_sqlite_error)?;
        let selected = u64::try_from(selected_count.max(0)).unwrap_or(0);
        let rated = u64::try_from(rated_count.max(0)).unwrap_or(0);
        stats.push(FactorStats {
            factor,
            selected_count: selected,
            rated_count: rated,
            average_helpfulness: if rated >= minimum_samples {
                avg_opt
            } else {
                None
            },
        });
    }
    Ok(stats)
}

fn load_factors(
    connection: &Connection,
    session_id: EntityId,
) -> Result<Vec<SessionFactor>, AppError> {
    let mut stmt = connection
        .prepare(
            "SELECT factor_key, intervention, helpfulness \
             FROM engagement_session_factors \
             WHERE session_id = ?1",
        )
        .map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map([entity_id_to_db(session_id)], |row| {
            let key: String = row.get(0)?;
            let intervention: Option<String> = row.get(1)?;
            let helpfulness: Option<i64> = row.get(2)?;
            Ok((key, intervention, helpfulness))
        })
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for row in rows {
        let (key, intervention, helpfulness) = row.map_err(map_sqlite_error)?;
        let factor = EngagementFactor::from_db_value(&key)?;
        let helpfulness = helpfulness.and_then(|v| u8::try_from(v).ok());
        out.push(SessionFactor {
            factor,
            intervention,
            helpfulness,
        });
    }
    out.sort_by_key(|f| f.factor);
    Ok(out)
}

struct SessionRow {
    id: String,
    task_label: String,
    objective_id: Option<String>,
    competency_id: Option<String>,
    status: String,
    planned_duration_minutes: Option<i64>,
    started_at_ms: i64,
    ended_at_ms: Option<i64>,
    actual_duration_seconds: Option<i64>,
    outcome_notes: Option<String>,
    created_at_ms: i64,
}

fn read_session_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow {
        id: row.get(0)?,
        task_label: row.get(1)?,
        objective_id: row.get(2)?,
        competency_id: row.get(3)?,
        status: row.get(4)?,
        planned_duration_minutes: row.get(5)?,
        started_at_ms: row.get(6)?,
        ended_at_ms: row.get(7)?,
        actual_duration_seconds: row.get(8)?,
        outcome_notes: row.get(9)?,
        created_at_ms: row.get(10)?,
    })
}

fn map_session_row(
    row: SessionRow,
    factors: Vec<SessionFactor>,
) -> Result<EngagementSession, AppError> {
    let id = parse_entity_id(&row.id, "engagement_session")?;
    let objective_id = row
        .objective_id
        .as_deref()
        .map(|s| parse_entity_id(s, "objective"))
        .transpose()?;
    let competency_id = row
        .competency_id
        .as_deref()
        .map(|s| parse_entity_id(s, "competency"))
        .transpose()?;
    let status = EngagementStatus::from_db_value(&row.status)?;
    let planned_duration_minutes = row
        .planned_duration_minutes
        .and_then(|v| u16::try_from(v).ok());

    Ok(EngagementSession {
        id,
        task_label: row.task_label,
        objective_id,
        competency_id,
        status,
        planned_duration_minutes,
        started_at_ms: row.started_at_ms,
        ended_at_ms: row.ended_at_ms,
        actual_duration_seconds: row.actual_duration_seconds,
        outcome_notes: row.outcome_notes,
        created_at_ms: row.created_at_ms,
        factors,
    })
}

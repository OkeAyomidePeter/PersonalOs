use rusqlite::Connection;

use crate::domain::engagement::{
    EngagementSession, EngagementStatus, FactorFeedback, FactorStats, SessionFactor,
    StartSessionDraft, validate_helpfulness,
};
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::progression::{XP_COMPLETED_SESSION, XpEventDraft};
use crate::domain::text::{MAX_DESCRIPTION_CHARS, validate_optional_text};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::{ServiceOutcome, progression_service};
use crate::storage::repositories::engagement_repo;

pub fn start_session(
    connection: &Connection,
    draft: StartSessionDraft,
    clock: &dyn Clock,
) -> Result<EngagementSession, AppError> {
    let validated = EngagementSession::validate_start(&draft)?;
    if let Some(active) = engagement_repo::find_active_session(connection)? {
        return Err(ValidationError::Conflict {
            message: format!(
                "Session '{}' ({}) is already active. Finish or interrupt it before starting another.",
                active.task_label, active.id
            ),
        }
        .into());
    }

    let now = clock.now_ms();
    let session = EngagementSession {
        id: new_entity_id(),
        task_label: validated.task_label,
        objective_id: validated.objective_id,
        competency_id: validated.competency_id,
        status: EngagementStatus::Active,
        planned_duration_minutes: validated.planned_duration_minutes,
        started_at_ms: now,
        ended_at_ms: None,
        actual_duration_seconds: None,
        outcome_notes: None,
        created_at_ms: now,
        factors: validated
            .factors
            .into_iter()
            .map(|f| SessionFactor {
                factor: f.factor,
                intervention: f.intervention,
                helpfulness: None,
            })
            .collect(),
    };

    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    engagement_repo::insert_session(&tx, &session)?;
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(session)
}

pub fn finish_session(
    connection: &Connection,
    id: EntityId,
    outcome: EngagementStatus,
    outcome_notes: Option<&str>,
    factor_feedback: &[FactorFeedback],
    clock: &dyn Clock,
) -> Result<ServiceOutcome<EngagementSession>, AppError> {
    if !outcome.is_terminal() {
        return Err(ValidationError::Conflict {
            message: "A session can only be finished as Completed, Partial, or Interrupted."
                .to_owned(),
        }
        .into());
    }
    let notes = validate_optional_text("outcome notes", outcome_notes, MAX_DESCRIPTION_CHARS)?;
    for item in factor_feedback {
        validate_helpfulness(item.helpfulness)?;
    }

    let session = engagement_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "engagement session",
        id: id.to_string(),
    })?;
    if session.status.is_terminal() {
        return Err(ValidationError::Conflict {
            message: "This engagement session has already ended.".to_owned(),
        }
        .into());
    }

    let now = clock.now_ms();
    let (elapsed_seconds, clock_moved_back) = session.elapsed_seconds(now);
    let mut warnings = Vec::new();
    if clock_moved_back {
        warnings.push(
            "System clock was earlier than session start; elapsed duration was recorded as 0 seconds."
                .to_owned(),
        );
    }

    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    engagement_repo::finish_session(
        &tx,
        id,
        outcome,
        now,
        elapsed_seconds,
        notes.as_deref(),
        factor_feedback,
    )?;

    if outcome == EngagementStatus::Completed {
        progression_service::award_once(
            &tx,
            XpEventDraft {
                event_type: "completed_engagement_session".to_owned(),
                points: XP_COMPLETED_SESSION,
                source_type: "engagement_session".to_owned(),
                source_id: id.to_string(),
                description: format!("Completed engagement session: {}", session.task_label),
            },
            clock,
        )?;
    }

    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;

    let updated = engagement_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "engagement session",
        id: id.to_string(),
    })?;
    Ok(ServiceOutcome::new(updated, warnings))
}

pub fn interrupt_session(
    connection: &Connection,
    id: EntityId,
    notes: Option<&str>,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<EngagementSession>, AppError> {
    finish_session(
        connection,
        id,
        EngagementStatus::Interrupted,
        notes,
        &[],
        clock,
    )
}

pub fn get_active_session(connection: &Connection) -> Result<Option<EngagementSession>, AppError> {
    engagement_repo::find_active_session(connection)
}

pub fn get_session_detail(
    connection: &Connection,
    id: EntityId,
) -> Result<EngagementSession, AppError> {
    engagement_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "engagement session",
        id: id.to_string(),
    })
}

pub fn list_sessions(
    connection: &Connection,
    status_filter: Option<EngagementStatus>,
    limit: usize,
    offset: usize,
) -> Result<Vec<EngagementSession>, AppError> {
    engagement_repo::list_sessions(connection, status_filter, limit, offset)
}

pub fn list_sessions_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<EngagementSession>, AppError> {
    engagement_repo::list_for_competency(connection, competency_id)
}

pub fn list_sessions_for_objective(
    connection: &Connection,
    objective_id: EntityId,
) -> Result<Vec<EngagementSession>, AppError> {
    engagement_repo::list_for_objective(connection, objective_id)
}

pub fn factor_statistics(
    connection: &Connection,
    minimum_samples: u64,
) -> Result<Vec<FactorStats>, AppError> {
    engagement_repo::factor_statistics(connection, minimum_samples)
}

use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::objective::{
    Objective, ObjectiveDraft, ObjectiveStatus, validate_objective_draft,
};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::storage::repositories::{competency_repo, objective_repo};
use rusqlite::Connection;

pub fn create_objective(
    connection: &Connection,
    draft: ObjectiveDraft,
    clock: &dyn Clock,
) -> Result<Objective, AppError> {
    let validated = validate_objective_draft(&draft)?;
    if validated.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "A new objective must not start archived.".to_owned(),
        }
        .into());
    }
    let now = clock.now_ms();
    let completed_at_ms = if validated.status == ObjectiveStatus::Completed {
        Some(now)
    } else {
        None
    };
    let obj = Objective {
        id: new_entity_id(),
        title: validated.title,
        description: validated.description,
        status: validated.status,
        start_date: validated.start_date,
        target_date: validated.target_date,
        completed_at_ms,
        created_at_ms: now,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    objective_repo::insert(connection, &obj)?;
    Ok(obj)
}
pub fn update_objective(
    connection: &Connection,
    id: EntityId,
    draft: ObjectiveDraft,
    clock: &dyn Clock,
) -> Result<Objective, AppError> {
    let existing = get_objective(connection, id)?;
    if existing.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Archived objective cannot be edited. Restore it first.".to_owned(),
        }
        .into());
    }
    let validated = validate_objective_draft(&draft)?;
    if validated.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Use archive action instead of selecting Archived.".to_owned(),
        }
        .into());
    }
    let now = clock.now_ms();
    let completed_at_ms = if validated.status == ObjectiveStatus::Completed {
        existing.completed_at_ms.or(Some(now))
    } else {
        None
    };
    let obj = Objective {
        id,
        title: validated.title,
        description: validated.description,
        status: validated.status,
        start_date: validated.start_date,
        target_date: validated.target_date,
        completed_at_ms,
        created_at_ms: existing.created_at_ms,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    objective_repo::update(connection, &obj)?;
    Ok(obj)
}

pub fn complete_objective(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Objective, AppError> {
    let mut obj = get_objective(connection, id)?;
    if obj.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Archived objective cannot be completed. Restore it first.".to_owned(),
        }
        .into());
    }
    if obj.status == ObjectiveStatus::Completed {
        return Ok(obj);
    }
    let now = clock.now_ms();
    obj.status = ObjectiveStatus::Completed;
    obj.completed_at_ms = Some(obj.completed_at_ms.unwrap_or(now));
    obj.updated_at_ms = now;
    objective_repo::update(connection, &obj)?;
    Ok(obj)
}
pub fn archive_objective(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Objective, AppError> {
    let mut obj = get_objective(connection, id)?;
    if obj.status.is_archived() {
        return Ok(obj);
    }
    let now = clock.now_ms();
    obj.status = ObjectiveStatus::Archived;
    obj.archived_at_ms = Some(now);
    obj.updated_at_ms = now;
    objective_repo::update(connection, &obj)?;
    Ok(obj)
}

pub fn restore_objective(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Objective, AppError> {
    let mut obj = get_objective(connection, id)?;
    if !obj.status.is_archived() {
        return Ok(obj);
    }
    let now = clock.now_ms();
    obj.status = ObjectiveStatus::Active;
    obj.archived_at_ms = None;
    obj.updated_at_ms = now;
    objective_repo::update(connection, &obj)?;
    Ok(obj)
}

pub fn get_objective(connection: &Connection, id: EntityId) -> Result<Objective, AppError> {
    objective_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "objective",
        id: id.to_string(),
    })
}
pub fn list_objectives(connection: &Connection) -> Result<Vec<Objective>, AppError> {
    objective_repo::list(connection)
}

pub fn link_competency(
    connection: &Connection,
    objective_id: EntityId,
    competency_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    get_objective(connection, objective_id)?;
    competency_repo::find_by_id(connection, competency_id)?.ok_or(AppError::NotFound {
        entity: "competency",
        id: competency_id.to_string(),
    })?;
    objective_repo::link_competency(connection, objective_id, competency_id, clock.now_ms())
}

pub fn unlink_competency(
    connection: &Connection,
    objective_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    get_objective(connection, objective_id)?;
    objective_repo::unlink_competency(connection, objective_id, competency_id)
}

pub fn list_competency_ids(
    connection: &Connection,
    objective_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    get_objective(connection, objective_id)?;
    objective_repo::list_competency_ids(connection, objective_id)
}

pub fn list_objectives_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Objective>, AppError> {
    objective_repo::list_for_competency(connection, competency_id)
}

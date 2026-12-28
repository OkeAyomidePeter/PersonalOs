use rusqlite::Connection;

use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::progression::{XP_PROJECT_COMPLETED, XpEventDraft};
use crate::domain::project::{Project, ProjectDraft, ProjectStatus, validate_project_draft};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::ServiceOutcome;
use crate::services::progression_service;
use crate::storage::repositories::{competency_repo, knowledge_repo, project_repo};

pub fn create_project(
    connection: &Connection,
    draft: ProjectDraft,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<Project>, AppError> {
    let validated = validate_project_draft(&draft)?;
    if validated.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "A new project must not start archived.".to_owned(),
        }
        .into());
    }
    let now = clock.now_ms();
    let completed_at_ms = if validated.status.is_completed() {
        Some(now)
    } else {
        None
    };
    let project = Project {
        id: new_entity_id(),
        title: validated.title,
        description: validated.description,
        status: validated.status,
        start_date: validated.start_date.clone(),
        target_date: validated.target_date.clone(),
        completed_at_ms,
        notes_md: validated.notes_md,
        created_at_ms: now,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    let mut warnings = Vec::new();
    if let (Some(s), Some(t)) = (&project.start_date, &project.target_date)
        && s > t
    {
        warnings.push(
            "Target date is earlier than start date. The dates were kept as entered.".to_owned(),
        );
    }
    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    project_repo::insert(&tx, &project)?;
    if project.status.is_completed() {
        award_completion_xp(&tx, &project, clock)?;
    }
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(ServiceOutcome::new(project, warnings))
}

pub fn update_project(
    connection: &Connection,
    id: EntityId,
    draft: ProjectDraft,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<Project>, AppError> {
    let existing = require_project(connection, id)?;
    if existing.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Archived project cannot be edited. Restore it first.".to_owned(),
        }
        .into());
    }
    let validated = validate_project_draft(&draft)?;
    if validated.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Use the archive action instead of selecting Archived.".to_owned(),
        }
        .into());
    }
    let now = clock.now_ms();
    let (status, completed_at_ms) = if validated.status.is_completed() {
        (
            ProjectStatus::Completed,
            existing.completed_at_ms.or(Some(now)),
        )
    } else {
        (validated.status, None)
    };
    let project = Project {
        id,
        title: validated.title,
        description: validated.description,
        status,
        start_date: validated.start_date.clone(),
        target_date: validated.target_date.clone(),
        completed_at_ms,
        notes_md: validated.notes_md,
        created_at_ms: existing.created_at_ms,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    let mut warnings = Vec::new();
    if let (Some(s), Some(t)) = (&project.start_date, &project.target_date)
        && s > t
    {
        warnings.push(
            "Target date is earlier than start date. The dates were kept as entered.".to_owned(),
        );
    }
    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    project_repo::update(&tx, &project)?;
    if !existing.status.is_completed() && project.status.is_completed() {
        award_completion_xp(&tx, &project, clock)?;
    }
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(ServiceOutcome::new(project, warnings))
}

pub fn complete_project(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Project, AppError> {
    let mut project = require_project(connection, id)?;
    if project.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Archived project cannot be completed. Restore it first.".to_owned(),
        }
        .into());
    }
    if project.status.is_completed() {
        return Ok(project); // idempotent: no timestamp corruption, no duplicate XP
    }
    let now = clock.now_ms();
    project.status = ProjectStatus::Completed;
    project.completed_at_ms = Some(now);
    project.updated_at_ms = now;
    let tx = connection
        .unchecked_transaction()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    project_repo::update(&tx, &project)?;
    award_completion_xp(&tx, &project, clock)?;
    tx.commit()
        .map_err(crate::storage::connection::map_sqlite_error)?;
    Ok(project)
}

pub fn archive_project(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Project, AppError> {
    let mut project = require_project(connection, id)?;
    if project.status.is_archived() {
        return Ok(project);
    }
    let now = clock.now_ms();
    project.status = ProjectStatus::Archived;
    project.archived_at_ms = Some(now);
    project.updated_at_ms = now;
    project_repo::update(connection, &project)?;
    Ok(project)
}

pub fn restore_project(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Project, AppError> {
    let mut project = require_project(connection, id)?;
    if !project.status.is_archived() {
        return Ok(project);
    }
    let now = clock.now_ms();
    project.status = ProjectStatus::Active;
    project.archived_at_ms = None;
    project.updated_at_ms = now;
    project_repo::update(connection, &project)?;
    Ok(project)
}

pub fn get_project(connection: &Connection, id: EntityId) -> Result<Project, AppError> {
    require_project(connection, id)
}
pub fn list_projects(connection: &Connection) -> Result<Vec<Project>, AppError> {
    project_repo::list(connection)
}

pub fn link_competency(
    connection: &Connection,
    project_id: EntityId,
    competency_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_project(connection, project_id)?;
    competency_repo::find_by_id(connection, competency_id)?.ok_or(AppError::NotFound {
        entity: "competency",
        id: competency_id.to_string(),
    })?;
    project_repo::link_competency(connection, project_id, competency_id, clock.now_ms())
}
pub fn link_knowledge(
    connection: &Connection,
    project_id: EntityId,
    knowledge_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_project(connection, project_id)?;
    knowledge_repo::find_by_id(connection, knowledge_id)?.ok_or(AppError::NotFound {
        entity: "knowledge item",
        id: knowledge_id.to_string(),
    })?;
    project_repo::link_knowledge(connection, project_id, knowledge_id, clock.now_ms())
}
pub fn list_competency_ids(
    connection: &Connection,
    project_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    require_project(connection, project_id)?;
    project_repo::list_competency_ids(connection, project_id)
}
pub fn list_knowledge_ids(
    connection: &Connection,
    project_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    require_project(connection, project_id)?;
    project_repo::list_knowledge_ids(connection, project_id)
}

pub fn list_projects_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<Project>, AppError> {
    project_repo::list_for_competency(connection, competency_id)
}

pub fn list_projects_for_knowledge(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<Vec<Project>, AppError> {
    project_repo::list_for_knowledge(connection, knowledge_id)
}

pub fn unlink_competency(
    connection: &Connection,
    project_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    require_project(connection, project_id)?;
    project_repo::unlink_competency(connection, project_id, competency_id)
}

pub fn unlink_knowledge(
    connection: &Connection,
    project_id: EntityId,
    knowledge_id: EntityId,
) -> Result<(), AppError> {
    require_project(connection, project_id)?;
    project_repo::unlink_knowledge(connection, project_id, knowledge_id)
}

fn award_completion_xp(
    connection: &Connection,
    project: &Project,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    progression_service::award_once(
        connection,
        XpEventDraft {
            event_type: "project_completed".to_owned(),
            points: XP_PROJECT_COMPLETED,
            source_type: "project".to_owned(),
            source_id: project.id.to_string(),
            description: "Project marked completed".to_owned(),
        },
        clock,
    )?;
    Ok(())
}
fn require_project(connection: &Connection, id: EntityId) -> Result<Project, AppError> {
    project_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "project",
        id: id.to_string(),
    })
}

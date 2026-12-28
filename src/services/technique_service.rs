use rusqlite::Connection;

use crate::domain::enums::TechniqueStatus;
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::technique::{
    NewTechnique, NewTechniqueTrial, Technique, TechniqueDetail, TechniqueFilter, TechniqueSort,
    TechniqueSummary, TechniqueTrial, UpdateTechnique,
};
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::ServiceOutcome;
use crate::services::validation::{validate_optional_text, validate_required_text};
use crate::storage::connection::map_sqlite_error;
use crate::storage::repositories::competency_repo;
use crate::storage::repositories::technique_repo;

pub fn create_technique(
    connection: &Connection,
    draft: NewTechnique,
    clock: &dyn Clock,
) -> Result<Technique, AppError> {
    let technique = build_technique(new_entity_id(), &draft, clock)?;
    technique_repo::insert(connection, &technique)?;
    Ok(technique)
}

pub fn update_technique(
    connection: &Connection,
    id: EntityId,
    draft: UpdateTechnique,
    clock: &dyn Clock,
) -> Result<Technique, AppError> {
    let existing = require_technique(connection, id)?;
    let mut technique = build_technique(id, &draft, clock)?;
    technique.created_at_ms = existing.created_at_ms;
    technique.status = existing.status;
    technique_repo::update(connection, &technique)?;
    Ok(technique)
}

pub fn get_technique(connection: &Connection, id: EntityId) -> Result<Technique, AppError> {
    require_technique(connection, id)
}

pub fn get_technique_detail(
    connection: &Connection,
    id: EntityId,
) -> Result<TechniqueDetail, AppError> {
    let technique = require_technique(connection, id)?;
    technique_repo::detail(connection, technique)
}

pub fn set_status(
    connection: &Connection,
    id: EntityId,
    next_status: TechniqueStatus,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<Technique>, AppError> {
    let mut technique = require_technique(connection, id)?;
    if !Technique::can_transition(technique.status, next_status) {
        return Err(ValidationError::Conflict {
            message: format!(
                "Cannot change status from {} to {}.",
                technique.status.label(),
                next_status.label()
            ),
        }
        .into());
    }
    let mut warnings = Vec::new();
    if next_status == TechniqueStatus::Adopted
        && technique_repo::trials_for(connection, id)?.is_empty()
    {
        warnings.push(
            "This technique has no recorded trials. Adoption is allowed, but consider recording one.".to_owned(),
        );
    }
    technique.status = next_status;
    technique.updated_at_ms = clock.now_ms();
    technique_repo::set_status(
        connection,
        technique.id,
        technique.status,
        technique.updated_at_ms,
    )?;
    Ok(ServiceOutcome::new(technique, warnings))
}

/// Replace all competency links atomically. Duplicate IDs are collapsed and an
/// unknown competency rolls the entire change back.
pub fn set_competencies(
    connection: &Connection,
    technique_id: EntityId,
    competency_ids: &[EntityId],
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_technique(connection, technique_id)?;
    let mut unique = Vec::new();
    for id in competency_ids {
        if !unique.contains(id) {
            unique.push(*id);
        }
    }
    for id in &unique {
        require_competency(connection, *id)?;
    }
    let transaction = connection
        .unchecked_transaction()
        .map_err(map_sqlite_error)?;
    technique_repo::unlink_all_competencies(&transaction, technique_id)?;
    for id in unique {
        technique_repo::link_competency(&transaction, technique_id, id, clock.now_ms())?;
    }
    transaction.commit().map_err(map_sqlite_error)?;
    Ok(())
}

pub fn record_trial(
    connection: &Connection,
    technique_id: EntityId,
    draft: NewTechniqueTrial,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<TechniqueTrial>, AppError> {
    require_technique(connection, technique_id)?;
    TechniqueTrial::validate(
        draft.trial_at_ms,
        draft.context.as_deref(),
        draft.outcome,
        draft.notes.as_deref(),
    )?;
    let now = clock.now_ms();
    let mut warnings = Vec::new();
    if draft.trial_at_ms > now {
        if !draft.allow_future {
            return Err(ValidationError::Conflict {
                message: "This trial is dated in the future. Confirm the date to record it."
                    .to_owned(),
            }
            .into());
        }
        warnings.push("The trial date is in the future and was recorded as requested.".to_owned());
    }
    let context = validate_optional_text(
        "trial context",
        draft.context.as_deref(),
        MAX_DESCRIPTION_CHARS,
    )?;
    let notes =
        validate_optional_text("trial notes", draft.notes.as_deref(), MAX_DESCRIPTION_CHARS)?;
    let trial = TechniqueTrial {
        id: draft.submission_id.unwrap_or_else(new_entity_id),
        technique_id,
        trial_at_ms: draft.trial_at_ms,
        context,
        outcome: draft.outcome,
        notes,
        created_at_ms: now,
    };
    technique_repo::insert_trial(connection, &trial)?;
    Ok(ServiceOutcome::new(trial, warnings))
}

pub fn list_techniques(
    connection: &Connection,
    filter: &TechniqueFilter,
    sort: TechniqueSort,
) -> Result<Vec<TechniqueSummary>, AppError> {
    technique_repo::list(connection, filter, sort)
}

pub fn list_trials(
    connection: &Connection,
    technique_id: EntityId,
) -> Result<Vec<TechniqueTrial>, AppError> {
    require_technique(connection, technique_id)?;
    technique_repo::trials_for(connection, technique_id)
}

fn build_technique<T: TechniqueDraft>(
    id: EntityId,
    draft: &T,
    clock: &dyn Clock,
) -> Result<Technique, AppError> {
    let name = validate_required_text("technique name", draft.name(), MAX_NAME_CHARS)?;
    let description =
        validate_optional_text("description", draft.description(), MAX_DESCRIPTION_CHARS)?;
    let procedure_md =
        validate_optional_text("procedure", draft.procedure_md(), MAX_DESCRIPTION_CHARS)?;
    let source_label =
        validate_optional_text("source label", draft.source_label(), MAX_NAME_CHARS)?;
    let source_uri = Technique::validate_source_uri(draft.source_uri())?;
    let now = clock.now_ms();
    Ok(Technique {
        id,
        name,
        description,
        procedure_md,
        source_label,
        source_uri,
        status: TechniqueStatus::Proposed,
        created_at_ms: now,
        updated_at_ms: now,
    })
}

trait TechniqueDraft {
    fn name(&self) -> &str;
    fn description(&self) -> Option<&str>;
    fn procedure_md(&self) -> Option<&str>;
    fn source_label(&self) -> Option<&str>;
    fn source_uri(&self) -> Option<&str>;
}

impl TechniqueDraft for NewTechnique {
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    fn procedure_md(&self) -> Option<&str> {
        self.procedure_md.as_deref()
    }
    fn source_label(&self) -> Option<&str> {
        self.source_label.as_deref()
    }
    fn source_uri(&self) -> Option<&str> {
        self.source_uri.as_deref()
    }
}

impl TechniqueDraft for UpdateTechnique {
    fn name(&self) -> &str {
        &self.name
    }
    fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    fn procedure_md(&self) -> Option<&str> {
        self.procedure_md.as_deref()
    }
    fn source_label(&self) -> Option<&str> {
        self.source_label.as_deref()
    }
    fn source_uri(&self) -> Option<&str> {
        self.source_uri.as_deref()
    }
}

fn require_technique(connection: &Connection, id: EntityId) -> Result<Technique, AppError> {
    technique_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "technique",
        id: id.to_string(),
    })
}

fn require_competency(connection: &Connection, id: EntityId) -> Result<(), AppError> {
    if competency_repo::find_by_id(connection, id)?.is_none() {
        return Err(AppError::NotFound {
            entity: "competency",
            id: id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::domain::enums::TechniqueTrialOutcome;

    #[test]
    fn trial_validation_accepts_empty_notes_but_rejects_invalid_dates() {
        assert!(
            crate::domain::technique::TechniqueTrial::validate(
                1_000,
                None,
                TechniqueTrialOutcome::Worked,
                None
            )
            .is_ok()
        );
        assert!(
            crate::domain::technique::TechniqueTrial::validate(
                0,
                None,
                TechniqueTrialOutcome::Worked,
                None
            )
            .is_err()
        );
    }
}

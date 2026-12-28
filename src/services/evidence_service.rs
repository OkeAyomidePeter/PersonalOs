use rusqlite::Connection;

use crate::domain::evidence::{Evidence, NewEvidence, UpdateEvidence, validate_evidence};
use crate::domain::ids::{EntityId, new_entity_id};
use crate::errors::AppError;
use crate::infrastructure::clock::Clock;
use crate::services::ServiceOutcome;
use crate::storage::repositories::evidence_repo;

pub fn create_evidence(
    connection: &Connection,
    draft: NewEvidence,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<Evidence>, AppError> {
    let validated = validate_evidence(&(&draft).into())?;
    let now = clock.now_ms();
    let evidence = Evidence {
        id: new_entity_id(),
        title: validated.title,
        evidence_type: validated.evidence_type,
        description: validated.description,
        text_content: validated.text_content,
        external_uri: validated.external_uri,
        local_file_path: validated.local_file_path,
        captured_at_ms: validated.captured_at_ms,
        created_at_ms: now,
        updated_at_ms: now,
    };
    evidence_repo::insert(connection, &evidence)?;
    Ok(ServiceOutcome::warn_if_missing_file(
        evidence,
        draft.local_file_path.as_deref(),
    ))
}

pub fn update_evidence(
    connection: &Connection,
    id: EntityId,
    draft: UpdateEvidence,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<Evidence>, AppError> {
    let existing = evidence_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "evidence",
        id: id.to_string(),
    })?;
    let validated = validate_evidence(&(&draft).into())?;
    let evidence = Evidence {
        id,
        title: validated.title,
        evidence_type: validated.evidence_type,
        description: validated.description,
        text_content: validated.text_content,
        external_uri: validated.external_uri,
        local_file_path: validated.local_file_path,
        captured_at_ms: validated.captured_at_ms,
        created_at_ms: existing.created_at_ms,
        updated_at_ms: clock.now_ms(),
    };
    evidence_repo::update(connection, &evidence)?;
    Ok(ServiceOutcome::warn_if_missing_file(
        evidence,
        draft.local_file_path.as_deref(),
    ))
}

pub fn list_evidence(connection: &Connection) -> Result<Vec<Evidence>, AppError> {
    evidence_repo::list(connection)
}

pub fn get_evidence(connection: &Connection, id: EntityId) -> Result<Evidence, AppError> {
    evidence_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "evidence",
        id: id.to_string(),
    })
}

pub fn delete_evidence(connection: &Connection, id: EntityId) -> Result<(), AppError> {
    evidence_repo::delete_unlinked(connection, id)
}

pub fn list_linked_assessment_ids(
    connection: &Connection,
    evidence_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    evidence_repo::list_assessment_ids_for_evidence(connection, evidence_id)
}

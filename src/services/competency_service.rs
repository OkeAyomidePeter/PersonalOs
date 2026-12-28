use rusqlite::Connection;

use crate::domain::competency::{
    Competency, CompetencyDetail, CompetencyFilter, CompetencyRelation, CompetencySort,
    CompetencySummary, DEFAULT_RUBRIC_JSON, NewCompetency, RubricDefinition, UpdateCompetency,
};
use crate::domain::enums::{CompetencyRelationType, CompetencyStatus};
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::attribute_service::archived_edit_error;
use crate::services::validation::{validate_optional_text, validate_required_text};
use crate::storage::repositories::{attribute_repo, competency_repo};

pub fn create_competency(
    connection: &Connection,
    draft: NewCompetency,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    if draft.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "A new competency must start active, in maintenance, or dormant.".to_owned(),
        }
        .into());
    }
    let (name, description) = validate_draft(&draft.name, draft.description.as_deref())?;
    let now = clock.now_ms();
    let competency = Competency {
        id: new_entity_id(),
        name,
        description,
        status: draft.status,
        rubric_json: DEFAULT_RUBRIC_JSON.to_owned(),
        created_at_ms: now,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    competency_repo::insert(connection, &competency)?;
    Ok(competency)
}

pub fn update_competency(
    connection: &Connection,
    id: EntityId,
    draft: UpdateCompetency,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    let mut competency = require_competency(connection, id)?;
    if competency.is_archived() {
        return Err(archived_edit_error("competency"));
    }
    if draft.status.is_archived() {
        return Err(ValidationError::Conflict {
            message: "Use the archive action instead of selecting Archived.".to_owned(),
        }
        .into());
    }
    let (name, description) = validate_draft(&draft.name, draft.description.as_deref())?;
    competency.name = name;
    competency.description = description;
    competency.status = draft.status;
    competency.updated_at_ms = clock.now_ms();
    competency_repo::update(connection, &competency)?;
    Ok(competency)
}

pub fn archive_competency(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    let mut competency = require_competency(connection, id)?;
    if competency.is_archived() {
        return Ok(competency);
    }
    let now = clock.now_ms();
    competency.status = CompetencyStatus::Archived;
    competency.archived_at_ms = Some(now);
    competency.updated_at_ms = now;
    competency_repo::set_status(
        connection,
        competency.id,
        competency.status,
        competency.updated_at_ms,
        competency.archived_at_ms,
    )?;
    Ok(competency)
}

pub fn restore_competency(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    let mut competency = require_competency(connection, id)?;
    if !competency.is_archived() {
        return Ok(competency);
    }
    competency.status = CompetencyStatus::Active;
    competency.archived_at_ms = None;
    competency.updated_at_ms = clock.now_ms();
    competency_repo::set_status(
        connection,
        competency.id,
        competency.status,
        competency.updated_at_ms,
        competency.archived_at_ms,
    )?;
    Ok(competency)
}

pub fn get_competency_detail(
    connection: &Connection,
    id: EntityId,
) -> Result<CompetencyDetail, AppError> {
    let competency = require_competency(connection, id)?;
    let attributes = competency_repo::attributes_for_competency(connection, id)?;
    let related = competency_repo::related_for(connection, id)?;
    let last_assessed_at_ms = competency_repo::latest_assessment_at(connection, id)?;
    Ok(CompetencyDetail {
        competency,
        attributes,
        related,
        last_assessed_at_ms,
    })
}

pub fn list_competencies(
    connection: &Connection,
    mut filter: CompetencyFilter,
    sort: CompetencySort,
) -> Result<Vec<CompetencySummary>, AppError> {
    filter.search = filter.search.trim().to_owned();
    filter.attribute_ids.sort_unstable();
    filter.attribute_ids.dedup();
    competency_repo::list(connection, &filter, sort)
}

pub fn competency_name_exists(
    connection: &Connection,
    name: &str,
    excluding: Option<EntityId>,
) -> Result<bool, AppError> {
    competency_repo::name_exists(connection, name, excluding)
}

pub fn link_attribute(
    connection: &Connection,
    competency_id: EntityId,
    attribute_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_competency(connection, competency_id)?;
    require_attribute(connection, attribute_id)?;
    attribute_repo::link_competency(connection, attribute_id, competency_id, clock.now_ms())
}

pub fn unlink_attribute(
    connection: &Connection,
    competency_id: EntityId,
    attribute_id: EntityId,
) -> Result<(), AppError> {
    require_competency(connection, competency_id)?;
    require_attribute(connection, attribute_id)?;
    attribute_repo::unlink_competency(connection, attribute_id, competency_id)
}

pub fn add_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_type: CompetencyRelationType,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    Competency::validate_relation(source_id, target_id, relation_type)?;
    require_competency(connection, source_id)?;
    require_competency(connection, target_id)?;

    let (source_id, target_id) = relation_type.canonical_pair(source_id, target_id);
    let relation = CompetencyRelation {
        source_id,
        target_id,
        relation_type,
        created_at_ms: clock.now_ms(),
    };
    competency_repo::insert_relation(connection, &relation)
}

pub fn remove_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_type: CompetencyRelationType,
) -> Result<(), AppError> {
    Competency::validate_relation(source_id, target_id, relation_type)?;
    require_competency(connection, source_id)?;
    require_competency(connection, target_id)?;

    let (source_id, target_id) = relation_type.canonical_pair(source_id, target_id);
    competency_repo::delete_relation(connection, source_id, target_id, relation_type)
}

fn require_competency(connection: &Connection, id: EntityId) -> Result<Competency, AppError> {
    competency_repo::find_by_id(connection, id)?.ok_or_else(|| AppError::NotFound {
        entity: "competency",
        id: id.to_string(),
    })
}

fn require_attribute(
    connection: &Connection,
    id: EntityId,
) -> Result<crate::domain::attribute::Attribute, AppError> {
    attribute_repo::find_by_id(connection, id)?.ok_or_else(|| AppError::NotFound {
        entity: "attribute",
        id: id.to_string(),
    })
}

pub fn update_competency_rubric(
    connection: &Connection,
    id: EntityId,
    rubric_json: &str,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    let competency = require_competency(connection, id)?;
    if competency.is_archived() {
        return Err(archived_edit_error("competency"));
    }
    let rubric_json = validate_rubric_json(rubric_json)?;
    competency_repo::update_rubric(connection, id, &rubric_json, clock.now_ms())?;
    require_competency(connection, id)
}

pub fn update_competency_rubric_definition(
    connection: &Connection,
    id: EntityId,
    rubric: &RubricDefinition,
    clock: &dyn Clock,
) -> Result<Competency, AppError> {
    let competency = require_competency(connection, id)?;
    if competency.is_archived() {
        return Err(archived_edit_error("competency"));
    }
    let validated = rubric.validate()?;
    let json = validated.to_json()?;
    competency_repo::update_rubric(connection, id, &json, clock.now_ms())?;
    require_competency(connection, id)
}

fn validate_rubric_json(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Required { field: "rubric" }.into());
    }
    let parsed: serde_json::Value = serde_json::from_str(trimmed).map_err(|_| {
        AppError::Validation(ValidationError::InvalidFormat {
            field: "rubric",
            reason: "must be valid JSON".to_owned(),
        })
    })?;
    let version = parsed
        .get("version")
        .and_then(serde_json::Value::as_i64)
        .ok_or(AppError::Validation(ValidationError::InvalidFormat {
            field: "rubric",
            reason: "must be a JSON object with a numeric version".to_owned(),
        }))?;
    if version != 1 {
        return Err(AppError::Validation(ValidationError::InvalidFormat {
            field: "rubric",
            reason: "must use supported rubric version 1".to_owned(),
        }));
    }
    if !parsed
        .get("criteria")
        .is_some_and(serde_json::Value::is_array)
    {
        return Err(AppError::Validation(ValidationError::InvalidFormat {
            field: "rubric",
            reason: "must contain a criteria array".to_owned(),
        }));
    }
    if let Ok(def) = RubricDefinition::parse_json(trimmed) {
        let validated = def.validate()?;
        return Ok(validated.to_json()?);
    }
    Ok(trimmed.to_owned())
}

fn validate_draft(
    name: &str,
    description: Option<&str>,
) -> Result<(String, Option<String>), AppError> {
    let name = validate_required_text("competency name", name, MAX_NAME_CHARS)?;
    let description = validate_optional_text("description", description, MAX_DESCRIPTION_CHARS)?;
    Ok((name, description))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::clock::FixedClock;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use tempfile::TempDir;

    fn migrated_connection() -> (TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("test.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    #[test]
    fn new_competencies_start_with_an_empty_rubric() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(1_000);
        let competency = create_competency(
            &connection,
            NewCompetency {
                name: "  Writing  ".to_owned(),
                description: None,
                status: CompetencyStatus::Active,
            },
            &clock,
        )
        .expect("create competency");
        assert_eq!(competency.name, "Writing");
        assert_eq!(competency.rubric_json, DEFAULT_RUBRIC_JSON);
        assert_eq!(competency.created_at_ms, 1_000);
    }

    #[test]
    fn creating_an_archived_competency_is_rejected() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(1_000);
        let error = create_competency(
            &connection,
            NewCompetency {
                name: "Writing".to_owned(),
                description: None,
                status: CompetencyStatus::Archived,
            },
            &clock,
        )
        .expect_err("archived create");
        assert!(matches!(
            error,
            AppError::Validation(ValidationError::Conflict { .. })
        ));
    }
}

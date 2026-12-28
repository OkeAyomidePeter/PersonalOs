use rusqlite::Connection;

use crate::domain::attribute::{
    Attribute, AttributeDetail, AttributeFilter, AttributeSort, AttributeSummary, NewAttribute,
    UpdateAttribute,
};
use crate::domain::enums::AttributeStatus;
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS};
use crate::errors::{AppError, ValidationError};
use crate::infrastructure::clock::Clock;
use crate::services::validation::{validate_optional_text, validate_required_text};
use crate::storage::connection::map_sqlite_error;
use crate::storage::repositories::{attribute_repo, competency_repo};

pub fn create_attribute(
    connection: &Connection,
    draft: NewAttribute,
    clock: &dyn Clock,
) -> Result<Attribute, AppError> {
    let (name, description) = validate_draft(&draft.name, draft.description.as_deref())?;
    let now = clock.now_ms();
    let attribute = Attribute {
        id: new_entity_id(),
        name,
        description,
        status: AttributeStatus::Active,
        sort_order: 0,
        created_at_ms: now,
        updated_at_ms: now,
        archived_at_ms: None,
    };
    attribute_repo::insert(connection, &attribute)?;
    Ok(attribute)
}

pub fn update_attribute(
    connection: &Connection,
    id: EntityId,
    draft: UpdateAttribute,
    clock: &dyn Clock,
) -> Result<Attribute, AppError> {
    let mut attribute = require_attribute(connection, id)?;
    if attribute.is_archived() {
        return Err(archived_edit_error("attribute"));
    }
    let (name, description) = validate_draft(&draft.name, draft.description.as_deref())?;
    attribute.name = name;
    attribute.description = description;
    attribute.updated_at_ms = clock.now_ms();
    attribute_repo::update(connection, &attribute)?;
    Ok(attribute)
}

pub fn archive_attribute(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Attribute, AppError> {
    let mut attribute = require_attribute(connection, id)?;
    if attribute.is_archived() {
        return Ok(attribute);
    }
    let now = clock.now_ms();
    attribute.status = AttributeStatus::Archived;
    attribute.archived_at_ms = Some(now);
    attribute.updated_at_ms = now;
    attribute_repo::set_status(
        connection,
        attribute.id,
        attribute.status,
        attribute.updated_at_ms,
        attribute.archived_at_ms,
    )?;
    Ok(attribute)
}

pub fn restore_attribute(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<Attribute, AppError> {
    let mut attribute = require_attribute(connection, id)?;
    if !attribute.is_archived() {
        return Ok(attribute);
    }
    attribute.status = AttributeStatus::Active;
    attribute.archived_at_ms = None;
    attribute.updated_at_ms = clock.now_ms();
    attribute_repo::set_status(
        connection,
        attribute.id,
        attribute.status,
        attribute.updated_at_ms,
        attribute.archived_at_ms,
    )?;
    Ok(attribute)
}

pub fn get_attribute(connection: &Connection, id: EntityId) -> Result<AttributeDetail, AppError> {
    let attribute = require_attribute(connection, id)?;
    let competencies = competency_repo::summaries_for_attribute(connection, id)?;
    Ok(AttributeDetail {
        attribute,
        competencies,
    })
}

pub fn list_attributes(
    connection: &Connection,
    mut filter: AttributeFilter,
    sort: AttributeSort,
) -> Result<Vec<AttributeSummary>, AppError> {
    filter.search = filter.search.trim().to_owned();
    attribute_repo::list(connection, &filter, sort)
}

pub fn attribute_name_exists(
    connection: &Connection,
    name: &str,
    excluding: Option<EntityId>,
) -> Result<bool, AppError> {
    attribute_repo::name_exists(connection, name, excluding)
}

/// Replace every competency link for an attribute in one transaction. Repeated
/// IDs are deduplicated and an unknown competency rolls back the whole change.
pub fn set_attribute_competencies(
    connection: &mut Connection,
    attribute_id: EntityId,
    competency_ids: &[EntityId],
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_attribute(connection, attribute_id)?;

    let unique_ids: std::collections::BTreeSet<EntityId> = competency_ids.iter().copied().collect();
    let now = clock.now_ms();
    let transaction = connection.transaction().map_err(map_sqlite_error)?;

    for competency_id in &unique_ids {
        if competency_repo::find_by_id(&transaction, *competency_id)?.is_none() {
            return Err(AppError::NotFound {
                entity: "competency",
                id: competency_id.to_string(),
            });
        }
    }

    let ids: Vec<EntityId> = unique_ids.into_iter().collect();
    attribute_repo::replace_competencies(&transaction, attribute_id, &ids, now)?;
    transaction.commit().map_err(map_sqlite_error)?;
    Ok(())
}

fn require_attribute(connection: &Connection, id: EntityId) -> Result<Attribute, AppError> {
    attribute_repo::find_by_id(connection, id)?.ok_or_else(|| AppError::NotFound {
        entity: "attribute",
        id: id.to_string(),
    })
}

fn validate_draft(
    name: &str,
    description: Option<&str>,
) -> Result<(String, Option<String>), AppError> {
    let name = validate_required_text("attribute name", name, MAX_NAME_CHARS)?;
    let description = validate_optional_text("description", description, MAX_DESCRIPTION_CHARS)?;
    Ok((name, description))
}

pub(crate) fn archived_edit_error(entity: &'static str) -> AppError {
    ValidationError::Conflict {
        message: format!("This {entity} is archived. Restore it before editing."),
    }
    .into()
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
    fn create_and_update_trim_text_and_preserve_timestamps() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(1_000);

        let created = create_attribute(
            &connection,
            NewAttribute {
                name: "  Health  ".to_owned(),
                description: Some("  Physical and mental  ".to_owned()),
            },
            &clock,
        )
        .expect("create attribute");
        assert_eq!(created.name, "Health");
        assert_eq!(created.description.as_deref(), Some("Physical and mental"));
        assert_eq!(created.status, AttributeStatus::Active);

        clock.advance_millis(500);
        let updated = update_attribute(
            &connection,
            created.id,
            UpdateAttribute {
                name: "Wellbeing".to_owned(),
                description: None,
            },
            &clock,
        )
        .expect("update attribute");
        assert_eq!(updated.name, "Wellbeing");
        assert_eq!(updated.description, None);
        assert_eq!(updated.created_at_ms, 1_000);
        assert_eq!(updated.updated_at_ms, 1_500);
    }

    #[test]
    fn invalid_names_are_rejected_before_storage() {
        let (_temp, connection) = migrated_connection();
        let clock = FixedClock::from_millis(1_000);

        let error = create_attribute(
            &connection,
            NewAttribute {
                name: "   ".to_owned(),
                description: None,
            },
            &clock,
        )
        .expect_err("blank name");
        assert!(matches!(
            error,
            AppError::Validation(ValidationError::Required { .. })
        ));

        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM attributes", [], |row| row.get(0))
            .expect("count");
        assert_eq!(count, 0);
    }
}

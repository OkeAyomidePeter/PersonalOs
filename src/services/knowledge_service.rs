use rusqlite::Connection;

use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{KnowledgeKind, KnowledgeStatus};
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::knowledge::{
    KnowledgeDetail, KnowledgeFilter, KnowledgeItem, KnowledgeRelation, KnowledgeSort,
    NewKnowledgeItem, UpdateKnowledgeItem,
};
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS};
use crate::errors::AppError;
use crate::infrastructure::clock::Clock;
use crate::services::ServiceOutcome;
use crate::services::attribute_service::archived_edit_error;
use crate::services::validation::{validate_optional_text, validate_required_text};
use crate::storage::connection::map_sqlite_error;
use crate::storage::repositories::competency_repo;
use crate::storage::repositories::knowledge_repo;

pub fn create_knowledge_item(
    connection: &Connection,
    draft: NewKnowledgeItem,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<KnowledgeItem>, AppError> {
    let item = build_item(new_entity_id(), &draft, clock)?;
    knowledge_repo::insert(connection, &item)?;
    Ok(ServiceOutcome::warn_if_missing_file(
        item,
        draft.local_file_path.as_deref(),
    ))
}

pub fn update_knowledge_item(
    connection: &Connection,
    id: EntityId,
    draft: UpdateKnowledgeItem,
    clock: &dyn Clock,
) -> Result<ServiceOutcome<KnowledgeItem>, AppError> {
    let existing = require_item(connection, id)?;
    if existing.is_archived() {
        return Err(archived_edit_error("knowledge item"));
    }
    let mut item = build_item(id, &draft, clock)?;
    item.created_at_ms = existing.created_at_ms;
    knowledge_repo::update(connection, &item)?;
    Ok(ServiceOutcome::warn_if_missing_file(
        item,
        draft.local_file_path.as_deref(),
    ))
}

pub fn get_knowledge_item(
    connection: &Connection,
    id: EntityId,
) -> Result<KnowledgeItem, AppError> {
    require_item(connection, id)
}

pub fn get_knowledge_detail(
    connection: &Connection,
    id: EntityId,
) -> Result<KnowledgeDetail, AppError> {
    let item = require_item(connection, id)?;
    knowledge_repo::detail(connection, item)
}

pub fn archive_knowledge_item(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<KnowledgeItem, AppError> {
    let mut item = require_item(connection, id)?;
    if item.is_archived() {
        return Ok(item);
    }
    let now = clock.now_ms();
    item.status = KnowledgeStatus::Archived;
    item.archived_at_ms = Some(now);
    item.updated_at_ms = now;
    knowledge_repo::set_status(
        connection,
        item.id,
        item.status,
        item.updated_at_ms,
        item.archived_at_ms,
    )?;
    Ok(item)
}

pub fn restore_knowledge_item(
    connection: &Connection,
    id: EntityId,
    clock: &dyn Clock,
) -> Result<KnowledgeItem, AppError> {
    let mut item = require_item(connection, id)?;
    if !item.is_archived() {
        return Ok(item);
    }
    item.status = KnowledgeStatus::Active;
    item.archived_at_ms = None;
    item.updated_at_ms = clock.now_ms();
    knowledge_repo::set_status(
        connection,
        item.id,
        item.status,
        item.updated_at_ms,
        item.archived_at_ms,
    )?;
    Ok(item)
}

pub fn link_competency(
    connection: &Connection,
    knowledge_id: EntityId,
    competency_id: EntityId,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_item(connection, knowledge_id)?;
    require_competency(connection, competency_id)?;
    knowledge_repo::link_competency(connection, knowledge_id, competency_id, clock.now_ms())
}

pub fn unlink_competency(
    connection: &Connection,
    knowledge_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    require_item(connection, knowledge_id)?;
    knowledge_repo::unlink_competency(connection, knowledge_id, competency_id)
}

pub fn competencies_for(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    require_item(connection, knowledge_id)?;
    knowledge_repo::competencies_for(connection, knowledge_id)
}

/// Replace all competency links atomically. Duplicate IDs are collapsed and an
/// unknown competency rolls the entire change back.
pub fn set_competencies(
    connection: &Connection,
    knowledge_id: EntityId,
    competency_ids: &[EntityId],
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_item(connection, knowledge_id)?;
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
    knowledge_repo::unlink_all_competencies(&transaction, knowledge_id)?;
    for id in unique {
        knowledge_repo::link_competency(&transaction, knowledge_id, id, clock.now_ms())?;
    }
    transaction.commit().map_err(map_sqlite_error)?;
    Ok(())
}

pub fn add_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_label: &str,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    insert_relation(
        connection,
        source_id,
        target_id,
        relation_label,
        false,
        clock,
    )
}

/// Symmetric relations are stored once in canonical ID order.
pub fn add_symmetric_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_label: &str,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    insert_relation(
        connection,
        source_id,
        target_id,
        relation_label,
        true,
        clock,
    )
}

pub fn remove_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_label: &str,
) -> Result<(), AppError> {
    require_item(connection, source_id)?;
    require_item(connection, target_id)?;
    let label = validate_relation_label(relation_label)?;
    knowledge_repo::delete_relation(connection, source_id, target_id, &label)
}

pub fn remove_symmetric_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_label: &str,
) -> Result<(), AppError> {
    require_item(connection, source_id)?;
    require_item(connection, target_id)?;
    let label = validate_relation_label(relation_label)?;
    let (source, target) = KnowledgeItem::canonical_relation_pair(source_id, target_id, true);
    knowledge_repo::delete_relation(connection, source, target, &label)
}

pub fn list_knowledge_items(
    connection: &Connection,
    filter: &KnowledgeFilter,
    sort: KnowledgeSort,
) -> Result<Vec<crate::domain::knowledge::KnowledgeSummary>, AppError> {
    knowledge_repo::list(connection, filter, sort)
}

pub fn list_knowledge_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<crate::domain::knowledge::KnowledgeSummary>, AppError> {
    knowledge_repo::list_for_competency(connection, competency_id)
}

fn insert_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    relation_label: &str,
    symmetric: bool,
    clock: &dyn Clock,
) -> Result<(), AppError> {
    require_item(connection, source_id)?;
    require_item(connection, target_id)?;
    KnowledgeItem::validate_relation(source_id, target_id, relation_label)?;
    let label = validate_relation_label(relation_label)?;
    let (source, target) = KnowledgeItem::canonical_relation_pair(source_id, target_id, symmetric);
    let relation = KnowledgeRelation {
        source_id: source,
        target_id: target,
        label,
        symmetric,
        created_at_ms: clock.now_ms(),
    };
    knowledge_repo::insert_relation(connection, &relation)
}

fn validate_relation_label(label: &str) -> Result<String, AppError> {
    Ok(validate_required_text(
        "relation label",
        label,
        crate::domain::knowledge::MAX_RELATION_LABEL_CHARS,
    )?)
}

fn build_item<T>(id: EntityId, draft: &T, clock: &dyn Clock) -> Result<KnowledgeItem, AppError>
where
    T: KnowledgeDraft,
{
    let title = validate_required_text("knowledge title", draft.title(), MAX_NAME_CHARS)?;
    let description =
        validate_optional_text("description", draft.description(), MAX_DESCRIPTION_CHARS)?;
    let body_md = validate_optional_text("body", draft.body_md(), MAX_DESCRIPTION_CHARS)?;
    let source_uri = KnowledgeItem::validate_source_uri(draft.source_uri())?;
    let local_file_path = validate_optional_text(
        "local file reference",
        draft.local_file_path(),
        MAX_DESCRIPTION_CHARS,
    )?;
    let now = clock.now_ms();
    Ok(KnowledgeItem {
        id,
        title,
        kind: draft.kind(),
        description,
        body_md,
        source_uri,
        local_file_path,
        status: KnowledgeStatus::Active,
        created_at_ms: now,
        updated_at_ms: now,
        archived_at_ms: None,
    })
}

trait KnowledgeDraft {
    fn title(&self) -> &str;
    fn kind(&self) -> KnowledgeKind;
    fn description(&self) -> Option<&str>;
    fn body_md(&self) -> Option<&str>;
    fn source_uri(&self) -> Option<&str>;
    fn local_file_path(&self) -> Option<&str>;
}

impl KnowledgeDraft for NewKnowledgeItem {
    fn title(&self) -> &str {
        &self.title
    }
    fn kind(&self) -> KnowledgeKind {
        self.kind
    }
    fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    fn body_md(&self) -> Option<&str> {
        self.body_md.as_deref()
    }
    fn source_uri(&self) -> Option<&str> {
        self.source_uri.as_deref()
    }
    fn local_file_path(&self) -> Option<&str> {
        self.local_file_path.as_deref()
    }
}

impl KnowledgeDraft for UpdateKnowledgeItem {
    fn title(&self) -> &str {
        &self.title
    }
    fn kind(&self) -> KnowledgeKind {
        self.kind
    }
    fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    fn body_md(&self) -> Option<&str> {
        self.body_md.as_deref()
    }
    fn source_uri(&self) -> Option<&str> {
        self.source_uri.as_deref()
    }
    fn local_file_path(&self) -> Option<&str> {
        self.local_file_path.as_deref()
    }
}

fn require_item(connection: &Connection, id: EntityId) -> Result<KnowledgeItem, AppError> {
    knowledge_repo::find_by_id(connection, id)?.ok_or(AppError::NotFound {
        entity: "knowledge item",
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
    use super::*;
    use crate::infrastructure::clock::FixedClock;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use tempfile::TempDir;

    #[test]
    fn service_rejects_blank_relation_labels() {
        let temp = TempDir::new().expect("temp dir");
        let mut connection = open_database(&temp.path().join("test.sqlite3")).expect("open");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        let clock = FixedClock::from_millis(1_000);
        let first = create_knowledge_item(
            &connection,
            NewKnowledgeItem {
                title: "One".to_owned(),
                kind: KnowledgeKind::Note,
                description: None,
                body_md: None,
                source_uri: None,
                local_file_path: None,
            },
            &clock,
        )
        .expect("first")
        .value
        .id;
        let second = create_knowledge_item(
            &connection,
            NewKnowledgeItem {
                title: "Two".to_owned(),
                kind: KnowledgeKind::Note,
                description: None,
                body_md: None,
                source_uri: None,
                local_file_path: None,
            },
            &clock,
        )
        .expect("second")
        .value
        .id;
        assert!(add_relation(&connection, first, second, " ", &clock).is_err());
        assert!(add_relation(&connection, first, first, "self", &clock).is_err());
    }
}

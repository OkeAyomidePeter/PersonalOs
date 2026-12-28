use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{KnowledgeKind, KnowledgeStatus, RelationDirection, StatusFilter};
use crate::domain::ids::EntityId;
use crate::domain::knowledge::{
    KnowledgeDetail, KnowledgeFilter, KnowledgeItem, KnowledgeRelation, KnowledgeSort,
    KnowledgeSummary, RelatedKnowledge,
};
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, item: &KnowledgeItem) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO knowledge_items \
             (id, title, kind, description, body_md, source_uri, local_file_path, \
              status, created_at_ms, updated_at_ms, archived_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                entity_id_to_db(item.id),
                item.title,
                item.kind.as_db_value(),
                item.description,
                item.body_md,
                item.source_uri,
                item.local_file_path,
                item.status.as_db_value(),
                item.created_at_ms,
                item.updated_at_ms,
                item.archived_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, item: &KnowledgeItem) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE knowledge_items \
             SET title = ?2, kind = ?3, description = ?4, body_md = ?5, \
                 source_uri = ?6, local_file_path = ?7, updated_at_ms = ?8 \
             WHERE id = ?1",
            params![
                entity_id_to_db(item.id),
                item.title,
                item.kind.as_db_value(),
                item.description,
                item.body_md,
                item.source_uri,
                item.local_file_path,
                item.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "knowledge item",
            id: item.id.to_string(),
        });
    }
    Ok(())
}

pub fn set_status(
    connection: &Connection,
    id: EntityId,
    status: KnowledgeStatus,
    updated_at_ms: i64,
    archived_at_ms: Option<i64>,
) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE knowledge_items \
             SET status = ?2, updated_at_ms = ?3, archived_at_ms = ?4 \
             WHERE id = ?1",
            params![
                entity_id_to_db(id),
                status.as_db_value(),
                updated_at_ms,
                archived_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "knowledge item",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(
    connection: &Connection,
    id: EntityId,
) -> Result<Option<KnowledgeItem>, AppError> {
    connection
        .query_row(
            "SELECT id, title, kind, description, body_md, source_uri, local_file_path, \
                    status, created_at_ms, updated_at_ms, archived_at_ms \
             FROM knowledge_items WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_item,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list(
    connection: &Connection,
    filter: &KnowledgeFilter,
    sort: KnowledgeSort,
) -> Result<Vec<KnowledgeSummary>, AppError> {
    let status_clause = match filter.status {
        StatusFilter::Active => "k.status = 'active'",
        StatusFilter::All => "1 = 1",
        StatusFilter::Archived => "k.status = 'archived'",
    };
    let kind_clause = filter.kind.map(|_| "k.kind = ?2").unwrap_or("1 = 1");
    let order_clause = match sort {
        KnowledgeSort::Name => "k.title COLLATE NOCASE ASC, k.id ASC",
        KnowledgeSort::LatestUpdate => "k.updated_at_ms DESC, k.title COLLATE NOCASE ASC, k.id ASC",
    };
    let sql = format!(
        "SELECT k.id, k.title, k.kind, k.description, k.status, \
                k.created_at_ms, k.updated_at_ms, k.archived_at_ms, \
                (SELECT COUNT(*) FROM knowledge_competencies kc WHERE kc.knowledge_id = k.id), \
                (SELECT COUNT(*) FROM knowledge_relations kr \
                 WHERE kr.source_knowledge_id = k.id OR kr.target_knowledge_id = k.id) \
         FROM knowledge_items k \
         WHERE {status_clause} AND {kind_clause} \
           AND (?1 = '' OR instr(lower(k.title), lower(?1)) > 0 \
                       OR instr(lower(coalesce(k.description, '')), lower(?1)) > 0) \
         ORDER BY {order_clause}"
    );
    let search = filter.search.trim();
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = if let Some(kind) = filter.kind {
        statement
            .query_map(params![search, kind.as_db_value()], map_summary)
            .map_err(map_sqlite_error)?
    } else {
        statement
            .query_map(params![search], map_summary)
            .map_err(map_sqlite_error)?
    };
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn list_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<KnowledgeSummary>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT k.id, k.title, k.kind, k.description, k.status, \
                    k.created_at_ms, k.updated_at_ms, k.archived_at_ms, \
                    (SELECT COUNT(*) FROM knowledge_competencies kc WHERE kc.knowledge_id = k.id), \
                    (SELECT COUNT(*) FROM knowledge_relations kr \
                     WHERE kr.source_knowledge_id = k.id OR kr.target_knowledge_id = k.id) \
             FROM knowledge_items k \
             JOIN knowledge_competencies kc ON kc.knowledge_id = k.id \
             WHERE kc.competency_id = ?1 \
             ORDER BY k.title COLLATE NOCASE ASC, k.id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(competency_id)], map_summary)
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn title_exists(
    connection: &Connection,
    title: &str,
    excluding: Option<EntityId>,
) -> Result<bool, AppError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM knowledge_items \
             WHERE title = ?1 COLLATE NOCASE AND (?2 IS NULL OR id <> ?2)",
            params![title.trim(), excluding.map(entity_id_to_db)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

pub fn insert_relation(
    connection: &Connection,
    relation: &KnowledgeRelation,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO knowledge_relations \
             (source_knowledge_id, target_knowledge_id, relation_label, symmetric, created_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                entity_id_to_db(relation.source_id),
                entity_id_to_db(relation.target_id),
                relation.label,
                relation.symmetric,
                relation.created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn delete_relation(
    connection: &Connection,
    source_id: EntityId,
    target_id: EntityId,
    label: &str,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM knowledge_relations \
             WHERE source_knowledge_id = ?1 AND target_knowledge_id = ?2 AND relation_label = ?3",
            params![
                entity_id_to_db(source_id),
                entity_id_to_db(target_id),
                label.trim(),
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn related_for(
    connection: &Connection,
    id: EntityId,
) -> Result<Vec<RelatedKnowledge>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT r.source_knowledge_id, r.target_knowledge_id, r.relation_label, \
                    r.symmetric, k.title, k.kind, k.status \
             FROM knowledge_relations r \
             JOIN knowledge_items k \
               ON k.id = CASE WHEN r.source_knowledge_id = ?1 \
                              THEN r.target_knowledge_id ELSE r.source_knowledge_id END \
             WHERE r.source_knowledge_id = ?1 OR r.target_knowledge_id = ?1 \
             ORDER BY k.title COLLATE NOCASE ASC, k.id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(id)], |row| {
            let source_value: String = row.get(0)?;
            let target_value: String = row.get(1)?;
            let source = parse_entity_id(&source_value, "knowledge item").map_err(to_sql_error)?;
            let other_value = if source == id {
                &target_value
            } else {
                &source_value
            };
            let other_id = parse_entity_id(other_value, "knowledge item").map_err(to_sql_error)?;
            let kind: String = row.get(5)?;
            let status: String = row.get(6)?;
            let direction = if source == id {
                RelationDirection::Outgoing
            } else {
                RelationDirection::Incoming
            };
            Ok(RelatedKnowledge {
                item_id: other_id,
                title: row.get(4)?,
                kind: KnowledgeKind::from_db_value(&kind)
                    .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
                archived: KnowledgeStatus::from_db_value(&status)
                    .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?
                    .is_archived(),
                label: row.get(2)?,
                symmetric: row.get(3)?,
                direction,
            })
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn link_competency(
    connection: &Connection,
    knowledge_id: EntityId,
    competency_id: EntityId,
    created_at_ms: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO knowledge_competencies \
             (knowledge_id, competency_id, created_at_ms) VALUES (?1, ?2, ?3)",
            params![
                entity_id_to_db(knowledge_id),
                entity_id_to_db(competency_id),
                created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_competency(
    connection: &Connection,
    knowledge_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM knowledge_competencies \
             WHERE knowledge_id = ?1 AND competency_id = ?2",
            params![
                entity_id_to_db(knowledge_id),
                entity_id_to_db(competency_id),
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_all_competencies(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM knowledge_competencies WHERE knowledge_id = ?1",
            params![entity_id_to_db(knowledge_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn competencies_for(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    crate::storage::repositories::competency_repo::summaries_for_knowledge(connection, knowledge_id)
}

fn map_item(row: &rusqlite::Row<'_>) -> Result<KnowledgeItem, rusqlite::Error> {
    let id: String = row.get(0)?;
    let kind: String = row.get(2)?;
    let status: String = row.get(7)?;
    Ok(KnowledgeItem {
        id: parse_entity_id(&id, "knowledge item").map_err(to_sql_error)?,
        title: row.get(1)?,
        kind: KnowledgeKind::from_db_value(&kind)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        description: row.get(3)?,
        body_md: row.get(4)?,
        source_uri: row.get(5)?,
        local_file_path: row.get(6)?,
        status: KnowledgeStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        created_at_ms: row.get(8)?,
        updated_at_ms: row.get(9)?,
        archived_at_ms: row.get(10)?,
    })
}

fn map_summary(row: &rusqlite::Row<'_>) -> Result<KnowledgeSummary, rusqlite::Error> {
    let id: String = row.get(0)?;
    let kind: String = row.get(2)?;
    let status: String = row.get(4)?;
    Ok(KnowledgeSummary {
        id: parse_entity_id(&id, "knowledge item").map_err(to_sql_error)?,
        title: row.get(1)?,
        kind: KnowledgeKind::from_db_value(&kind)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        description: row.get(3)?,
        status: KnowledgeStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        created_at_ms: row.get(5)?,
        updated_at_ms: row.get(6)?,
        archived_at_ms: row.get(7)?,
        linked_competency_count: row.get(8)?,
        linked_item_count: row.get(9)?,
    })
}

/// Convenience for detail views; joins are kept in repositories, not UI code.
pub fn detail(connection: &Connection, item: KnowledgeItem) -> Result<KnowledgeDetail, AppError> {
    let id = item.id;
    Ok(KnowledgeDetail {
        item,
        related: related_for(connection, id)?,
        competencies: competencies_for(connection, id)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::clock::{Clock, FixedClock};
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use tempfile::TempDir;

    fn migrated_connection() -> (TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("repo.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    fn item(id: u128, title: &str, kind: KnowledgeKind) -> KnowledgeItem {
        KnowledgeItem {
            id: EntityId::from_u128(id),
            title: title.to_owned(),
            kind,
            description: None,
            body_md: None,
            source_uri: None,
            local_file_path: None,
            status: KnowledgeStatus::Active,
            created_at_ms: 1,
            updated_at_ms: 1,
            archived_at_ms: None,
        }
    }

    #[test]
    fn rows_round_trip_and_listing_honours_status_kind_and_search() {
        let (_temp, connection) = migrated_connection();
        insert(
            &connection,
            &item(1, "Systems thinking", KnowledgeKind::Discipline),
        )
        .expect("insert discipline");
        insert(
            &connection,
            &item(2, "Feedback loop", KnowledgeKind::Concept),
        )
        .expect("insert concept");
        let mut archived = item(3, "Old model", KnowledgeKind::Model);
        archived.status = KnowledgeStatus::Archived;
        archived.archived_at_ms = Some(2);
        insert(&connection, &archived).expect("insert archived");

        let mut found = find_by_id(&connection, EntityId::from_u128(1))
            .expect("find")
            .expect("present");
        found.description = Some("A field of study".to_owned());
        found.updated_at_ms = 3;
        update(&connection, &found).expect("update");

        let active = list(
            &connection,
            &KnowledgeFilter::default(),
            KnowledgeSort::Name,
        )
        .expect("active list");
        let titles: Vec<&str> = active.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(titles, ["Feedback loop", "Systems thinking"]);

        let concepts = list(
            &connection,
            &KnowledgeFilter {
                kind: Some(KnowledgeKind::Concept),
                ..KnowledgeFilter::default()
            },
            KnowledgeSort::Name,
        )
        .expect("concept list");
        assert_eq!(concepts.len(), 1);
        assert_eq!(concepts[0].title, "Feedback loop");

        let searched = list(
            &connection,
            &KnowledgeFilter {
                status: StatusFilter::All,
                search: "field of study".to_owned(),
                ..KnowledgeFilter::default()
            },
            KnowledgeSort::Name,
        )
        .expect("description search");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].title, "Systems thinking");

        let archived = list(
            &connection,
            &KnowledgeFilter {
                status: StatusFilter::Archived,
                ..KnowledgeFilter::default()
            },
            KnowledgeSort::LatestUpdate,
        )
        .expect("archived list");
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].title, "Old model");

        assert!(title_exists(&connection, "systems THINKING", None).expect("exists"));
        assert!(
            !title_exists(
                &connection,
                "Systems thinking",
                Some(EntityId::from_u128(1))
            )
            .expect("excluded")
        );

        set_status(
            &connection,
            EntityId::from_u128(2),
            KnowledgeStatus::Archived,
            4,
            Some(4),
        )
        .expect("archive");
        assert!(
            find_by_id(&connection, EntityId::from_u128(2))
                .expect("find")
                .expect("present")
                .is_archived()
        );
    }

    #[test]
    fn relations_and_competency_links_are_idempotent_and_readable_from_both_sides() {
        let (_temp, connection) = migrated_connection();
        insert(&connection, &item(1, "Alpha", KnowledgeKind::Concept)).expect("alpha");
        insert(&connection, &item(2, "Beta", KnowledgeKind::Concept)).expect("beta");
        let relation = KnowledgeRelation {
            source_id: EntityId::from_u128(1),
            target_id: EntityId::from_u128(2),
            label: "supports".to_owned(),
            symmetric: false,
            created_at_ms: 5,
        };
        insert_relation(&connection, &relation).expect("link");
        insert_relation(&connection, &relation).expect("duplicate ignored");

        let outgoing = related_for(&connection, EntityId::from_u128(1)).expect("outgoing");
        assert_eq!(outgoing.len(), 1);
        assert_eq!(outgoing[0].item_id, EntityId::from_u128(2));
        assert_eq!(outgoing[0].direction, RelationDirection::Outgoing);
        assert_eq!(outgoing[0].label, "supports");

        let incoming = related_for(&connection, EntityId::from_u128(2)).expect("incoming");
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].item_id, EntityId::from_u128(1));
        assert_eq!(incoming[0].direction, RelationDirection::Incoming);

        delete_relation(
            &connection,
            EntityId::from_u128(1),
            EntityId::from_u128(2),
            "supports",
        )
        .expect("unlink");
        assert!(
            related_for(&connection, EntityId::from_u128(1))
                .expect("after unlink")
                .is_empty()
        );

        let clock = FixedClock::from_millis(500);
        let competency = crate::domain::competency::Competency {
            id: EntityId::from_u128(20),
            name: "Reasoning".to_owned(),
            description: None,
            status: crate::domain::enums::CompetencyStatus::Active,
            rubric_json: crate::domain::competency::DEFAULT_RUBRIC_JSON.to_owned(),
            created_at_ms: clock.now_ms(),
            updated_at_ms: clock.now_ms(),
            archived_at_ms: None,
        };
        crate::storage::repositories::competency_repo::insert(&connection, &competency)
            .expect("competency");
        link_competency(
            &connection,
            EntityId::from_u128(1),
            competency.id,
            clock.now_ms(),
        )
        .expect("link competency");
        link_competency(
            &connection,
            EntityId::from_u128(1),
            competency.id,
            clock.now_ms(),
        )
        .expect("duplicate link ignored");
        assert_eq!(
            competencies_for(&connection, EntityId::from_u128(1))
                .expect("competencies")
                .len(),
            1
        );
        unlink_competency(&connection, EntityId::from_u128(1), competency.id)
            .expect("unlink competency");
        assert!(
            competencies_for(&connection, EntityId::from_u128(1))
                .expect("competencies")
                .is_empty()
        );
    }

    #[test]
    fn missing_rows_are_reported_by_mutations() {
        let (_temp, connection) = migrated_connection();
        let missing = EntityId::from_u128(99);
        assert!(matches!(
            set_status(&connection, missing, KnowledgeStatus::Archived, 2, Some(2)),
            Err(AppError::NotFound { .. })
        ));
        let mut absent = item(99, "Absent", KnowledgeKind::Note);
        absent.updated_at_ms = 2;
        assert!(matches!(
            update(&connection, &absent),
            Err(AppError::NotFound { .. })
        ));
    }
}

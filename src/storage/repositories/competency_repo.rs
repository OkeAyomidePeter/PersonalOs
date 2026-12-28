use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::domain::assessment::{AssessmentKind, AssessmentLevelInput, derive_displayed_level};
use crate::domain::attribute::AttributeSummary;
use crate::domain::competency::{
    Competency, CompetencyFilter, CompetencyLevel, CompetencyRelation, CompetencySort,
    CompetencySummary, DisplayedCompetencyLevel, RelatedCompetency,
};
use crate::domain::enums::{
    CompetencyRelationType, CompetencyStatus, RelationDirection, StatusFilter,
};
use crate::domain::ids::EntityId;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

const SUMMARY_COLUMNS: &str = "c.id, c.name, c.description, c.status, \
     c.created_at_ms, c.updated_at_ms, c.archived_at_ms, \
     (SELECT COUNT(*) FROM attribute_competencies ac WHERE ac.competency_id = c.id), \
     (SELECT MAX(a.assessed_at_ms) FROM assessments a \
       WHERE a.competency_id = c.id AND a.is_voided = 0)";

pub fn insert(connection: &Connection, competency: &Competency) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO competencies \
             (id, name, description, status, rubric_json, created_at_ms, updated_at_ms, archived_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entity_id_to_db(competency.id),
                competency.name,
                competency.description,
                competency.status.as_db_value(),
                competency.rubric_json,
                competency.created_at_ms,
                competency.updated_at_ms,
                competency.archived_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, competency: &Competency) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE competencies \
             SET name = ?2, description = ?3, status = ?4, updated_at_ms = ?5 \
             WHERE id = ?1",
            params![
                entity_id_to_db(competency.id),
                competency.name,
                competency.description,
                competency.status.as_db_value(),
                competency.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "competency",
            id: competency.id.to_string(),
        });
    }
    Ok(())
}

pub fn update_rubric(
    connection: &Connection,
    id: EntityId,
    rubric_json: &str,
    updated_at_ms: i64,
) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE competencies SET rubric_json = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![entity_id_to_db(id), rubric_json, updated_at_ms],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "competency",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn set_status(
    connection: &Connection,
    id: EntityId,
    status: CompetencyStatus,
    updated_at_ms: i64,
    archived_at_ms: Option<i64>,
) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE competencies \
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
            entity: "competency",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Competency>, AppError> {
    connection
        .query_row(
            "SELECT id, name, description, status, rubric_json, created_at_ms, updated_at_ms, archived_at_ms \
             FROM competencies WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_competency,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list(
    connection: &Connection,
    filter: &CompetencyFilter,
    sort: CompetencySort,
) -> Result<Vec<CompetencySummary>, AppError> {
    let status_clause = match filter.status {
        StatusFilter::Active => "c.status = 'active'",
        StatusFilter::All => "1 = 1",
        StatusFilter::Archived => "c.status = 'archived'",
    };
    let order_clause = match sort {
        CompetencySort::Name => "c.name COLLATE NOCASE ASC, c.id ASC",
        CompetencySort::LastAssessment => {
            "last_assessed_at_ms DESC, c.name COLLATE NOCASE ASC, c.id ASC"
        }
        CompetencySort::LatestUpdate => "c.updated_at_ms DESC, c.name COLLATE NOCASE ASC, c.id ASC",
    };

    let mut values: Vec<String> = vec![filter.search.trim().to_owned()];
    let attribute_clause = if filter.attribute_ids.is_empty() {
        String::new()
    } else {
        let placeholders = (0..filter.attribute_ids.len())
            .map(|index| format!("?{}", index + 2))
            .collect::<Vec<_>>()
            .join(", ");
        values.extend(filter.attribute_ids.iter().map(|id| entity_id_to_db(*id)));
        format!(
            "AND EXISTS (SELECT 1 FROM attribute_competencies ac \
             WHERE ac.competency_id = c.id AND ac.attribute_id IN ({placeholders}))"
        )
    };

    let sql = format!(
        "SELECT {SUMMARY_COLUMNS} FROM competencies c \
         WHERE {status_clause} \
           AND (?1 = '' OR instr(lower(c.name), lower(?1)) > 0) \
           {attribute_clause} \
         ORDER BY {order_clause}"
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params_from_iter(values.iter()), map_competency_summary)
        .map_err(map_sqlite_error)?;
    let mut summaries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)?;
    populate_displayed_levels(connection, &mut summaries)?;
    Ok(summaries)
}

pub fn summaries_for_attribute(
    connection: &Connection,
    attribute_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS} FROM competencies c \
         WHERE EXISTS (SELECT 1 FROM attribute_competencies ac \
                       WHERE ac.attribute_id = ?1 AND ac.competency_id = c.id) \
         ORDER BY c.name COLLATE NOCASE ASC, c.id ASC"
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(
            params![entity_id_to_db(attribute_id)],
            map_competency_summary,
        )
        .map_err(map_sqlite_error)?;
    let mut summaries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)?;
    populate_displayed_levels(connection, &mut summaries)?;
    Ok(summaries)
}

pub fn summaries_for_knowledge(
    connection: &Connection,
    knowledge_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS} FROM competencies c \
         WHERE EXISTS (SELECT 1 FROM knowledge_competencies kc \
                       WHERE kc.knowledge_id = ?1 AND kc.competency_id = c.id) \
         ORDER BY c.name COLLATE NOCASE ASC, c.id ASC"
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(
            params![entity_id_to_db(knowledge_id)],
            map_competency_summary,
        )
        .map_err(map_sqlite_error)?;
    let mut summaries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)?;
    populate_displayed_levels(connection, &mut summaries)?;
    Ok(summaries)
}

pub fn summaries_for_technique(
    connection: &Connection,
    technique_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    let sql = format!(
        "SELECT {SUMMARY_COLUMNS} FROM competencies c \
         WHERE EXISTS (SELECT 1 FROM technique_competencies tc \
                       WHERE tc.technique_id = ?1 AND tc.competency_id = c.id) \
         ORDER BY c.name COLLATE NOCASE ASC, c.id ASC"
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(
            params![entity_id_to_db(technique_id)],
            map_competency_summary,
        )
        .map_err(map_sqlite_error)?;
    let mut summaries = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)?;
    populate_displayed_levels(connection, &mut summaries)?;
    Ok(summaries)
}

fn populate_displayed_levels(
    connection: &Connection,
    summaries: &mut [CompetencySummary],
) -> Result<(), AppError> {
    if summaries.is_empty() {
        return Ok(());
    }
    let placeholders = (1..=summaries.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let ids: Vec<String> = summaries.iter().map(|s| entity_id_to_db(s.id)).collect();
    let sql = format!(
        "SELECT competency_id, kind, is_voided, level_awarded, assessed_at_ms, created_at_ms, id \
         FROM assessments \
         WHERE competency_id IN ({placeholders}) AND is_voided = 0 AND kind = 'demonstrated'"
    );
    let mut stmt = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params_from_iter(ids.iter()), |row| {
            let comp_id_raw: String = row.get(0)?;
            let kind_raw: String = row.get(1)?;
            let is_voided: i64 = row.get(2)?;
            let level_raw: u8 = row.get(3)?;
            let assessed_at_ms: i64 = row.get(4)?;
            let created_at_ms: i64 = row.get(5)?;
            let id_raw: String = row.get(6)?;
            Ok((
                comp_id_raw,
                kind_raw,
                is_voided,
                level_raw,
                assessed_at_ms,
                created_at_ms,
                id_raw,
            ))
        })
        .map_err(map_sqlite_error)?;

    let mut grouped: HashMap<EntityId, Vec<AssessmentLevelInput>> = HashMap::new();
    for row in rows {
        let (comp_id_raw, kind_raw, is_voided, level_raw, assessed_at_ms, created_at_ms, id_raw) =
            row.map_err(map_sqlite_error)?;
        let comp_id = parse_entity_id(&comp_id_raw, "competency")?;
        let kind = AssessmentKind::from_db_value(&kind_raw)?;
        let level_awarded = CompetencyLevel::new(level_raw)?;
        let id = parse_entity_id(&id_raw, "assessment")?;
        grouped
            .entry(comp_id)
            .or_default()
            .push(AssessmentLevelInput {
                kind,
                is_voided: is_voided != 0,
                level_awarded,
                assessed_at_ms,
                created_at_ms,
                id,
            });
    }

    for summary in summaries {
        if let Some(inputs) = grouped.get(&summary.id) {
            summary.displayed_level = derive_displayed_level(inputs);
        }
    }
    Ok(())
}

pub fn latest_assessment_at(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Option<i64>, AppError> {
    connection
        .query_row(
            "SELECT MAX(assessed_at_ms) FROM assessments \
             WHERE competency_id = ?1 AND is_voided = 0",
            params![entity_id_to_db(competency_id)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)
}

pub fn attributes_for_competency(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<AttributeSummary>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT a.id, a.name, a.description, a.status, a.sort_order, \
                    a.created_at_ms, a.updated_at_ms, a.archived_at_ms, \
                    (SELECT COUNT(*) FROM attribute_competencies ac2 WHERE ac2.attribute_id = a.id) \
             FROM attributes a \
             JOIN attribute_competencies ac ON ac.attribute_id = a.id \
             WHERE ac.competency_id = ?1 \
             ORDER BY a.name COLLATE NOCASE ASC, a.id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(competency_id)], |row| {
            let status: String = row.get(3)?;
            let id: String = row.get(0)?;
            Ok(AttributeSummary {
                id: parse_entity_id(&id, "attribute").map_err(to_sql_error)?,
                name: row.get(1)?,
                description: row.get(2)?,
                status: crate::domain::enums::AttributeStatus::from_db_value(&status)
                    .map_err(|error| to_sql_error(error.into()))?,
                sort_order: row.get(4)?,
                created_at_ms: row.get(5)?,
                updated_at_ms: row.get(6)?,
                archived_at_ms: row.get(7)?,
                linked_competency_count: row.get(8)?,
            })
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn name_exists(
    connection: &Connection,
    name: &str,
    excluding: Option<EntityId>,
) -> Result<bool, AppError> {
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM competencies \
             WHERE name = ?1 COLLATE NOCASE AND (?2 IS NULL OR id <> ?2)",
            params![name.trim(), excluding.map(entity_id_to_db)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

pub fn insert_relation(
    connection: &Connection,
    relation: &CompetencyRelation,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO competency_relations \
             (source_competency_id, target_competency_id, relation_type, created_at_ms) \
             VALUES (?1, ?2, ?3, ?4)",
            params![
                entity_id_to_db(relation.source_id),
                entity_id_to_db(relation.target_id),
                relation.relation_type.as_db_value(),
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
    relation_type: CompetencyRelationType,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM competency_relations \
             WHERE source_competency_id = ?1 AND target_competency_id = ?2 AND relation_type = ?3",
            params![
                entity_id_to_db(source_id),
                entity_id_to_db(target_id),
                relation_type.as_db_value(),
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn related_for(
    connection: &Connection,
    competency_id: EntityId,
) -> Result<Vec<RelatedCompetency>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT r.relation_type, r.created_at_ms, \
                    CASE WHEN r.source_competency_id = ?1 \
                         THEN r.target_competency_id ELSE r.source_competency_id END AS other_id, \
                    CASE WHEN r.source_competency_id = ?1 THEN 0 ELSE 1 END AS incoming, \
                    c.name, c.status \
             FROM competency_relations r \
             JOIN competencies c ON c.id = CASE WHEN r.source_competency_id = ?1 \
                                                THEN r.target_competency_id \
                                                ELSE r.source_competency_id END \
             WHERE r.source_competency_id = ?1 OR r.target_competency_id = ?1 \
             ORDER BY c.name COLLATE NOCASE ASC, c.id ASC, r.relation_type ASC",
        )
        .map_err(map_sqlite_error)?;
    let id = entity_id_to_db(competency_id);
    let rows = statement
        .query_map(params![id], |row| {
            let relation_type: String = row.get(0)?;
            let other_id: String = row.get(2)?;
            let incoming: i64 = row.get(3)?;
            let status: String = row.get(5)?;
            Ok(RelatedCompetency {
                competency_id: parse_entity_id(&other_id, "related competency")
                    .map_err(to_sql_error)?,
                name: row.get(4)?,
                status: CompetencyStatus::from_db_value(&status)
                    .map_err(|error| to_sql_error(error.into()))?,
                relation_type: CompetencyRelationType::from_db_value(&relation_type)
                    .map_err(|error| to_sql_error(error.into()))?,
                direction: if incoming == 0 {
                    RelationDirection::Outgoing
                } else {
                    RelationDirection::Incoming
                },
                created_at_ms: row.get(1)?,
            })
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub(crate) fn map_competency(row: &rusqlite::Row<'_>) -> rusqlite::Result<Competency> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(Competency {
        id: parse_entity_id(&id, "competency").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        status: CompetencyStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(error.into()))?,
        rubric_json: row.get(4)?,
        created_at_ms: row.get(5)?,
        updated_at_ms: row.get(6)?,
        archived_at_ms: row.get(7)?,
    })
}

fn map_competency_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<CompetencySummary> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    let last_assessed_at_ms: Option<i64> = row.get(8)?;
    // Displayed level is derived in service/UI detail paths for now; list uses
    // latest demonstrated assessment timestamp presence only as a cheap signal.
    let displayed_level = if last_assessed_at_ms.is_some() {
        // Placeholder; real level resolved by get_current_level when needed.
        DisplayedCompetencyLevel::Unassessed
    } else {
        DisplayedCompetencyLevel::Unassessed
    };
    Ok(CompetencySummary {
        id: parse_entity_id(&id, "competency").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        status: CompetencyStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(error.into()))?,
        displayed_level,
        created_at_ms: row.get(4)?,
        updated_at_ms: row.get(5)?,
        archived_at_ms: row.get(6)?,
        linked_attribute_count: row.get(7)?,
        last_assessed_at_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attribute::Attribute;
    use crate::domain::enums::AttributeStatus;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use crate::storage::repositories::attribute_repo;
    use rusqlite::params;
    use tempfile::TempDir;

    fn migrated_connection() -> (TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("repo.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    fn competency(id: u128, name: &str) -> Competency {
        Competency {
            id: EntityId::from_u128(id),
            name: name.to_owned(),
            description: None,
            status: CompetencyStatus::Active,
            rubric_json: crate::domain::competency::DEFAULT_RUBRIC_JSON.to_owned(),
            created_at_ms: 1,
            updated_at_ms: 1,
            archived_at_ms: None,
        }
    }

    fn attribute(id: u128, name: &str, status: AttributeStatus) -> Attribute {
        Attribute {
            id: EntityId::from_u128(id),
            name: name.to_owned(),
            description: None,
            status,
            sort_order: 0,
            created_at_ms: 1,
            updated_at_ms: 1,
            archived_at_ms: status.is_archived().then_some(1),
        }
    }

    #[test]
    fn rows_round_trip_filters_and_latest_assessment_ignores_voided_rows() {
        let (_temp, connection) = migrated_connection();
        insert(&connection, &competency(1, "Alpha")).expect("insert alpha");
        insert(&connection, &competency(2, "Beta")).expect("insert beta");

        let mut found = find_by_id(&connection, EntityId::from_u128(1))
            .expect("find")
            .expect("present");
        assert_eq!(found.name, "Alpha");
        found.name = "Zeta".to_owned();
        found.status = CompetencyStatus::Maintenance;
        found.updated_at_ms = 2;
        update(&connection, &found).expect("update");

        let all = list(
            &connection,
            &CompetencyFilter {
                status: StatusFilter::All,
                ..CompetencyFilter::default()
            },
            CompetencySort::Name,
        )
        .expect("list");
        let names: Vec<&str> = all.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Beta", "Zeta"]);
        assert!(all.iter().all(|row| row.displayed_level.is_unassessed()));

        let updates = list(
            &connection,
            &CompetencyFilter {
                status: StatusFilter::All,
                ..CompetencyFilter::default()
            },
            CompetencySort::LatestUpdate,
        )
        .expect("latest update list");
        assert_eq!(updates[0].name, "Zeta");

        assert!(name_exists(&connection, "ZETA", None).expect("exists"));
        assert!(!name_exists(&connection, "Zeta", Some(EntityId::from_u128(1))).expect("excluded"));

        assert_eq!(
            latest_assessment_at(&connection, EntityId::from_u128(1)).expect("latest"),
            None
        );

        let assessment_id = EntityId::from_u128(500).to_string();
        connection
            .execute(
                "INSERT INTO assessments \
                 (id, competency_id, kind, assessment_type, assessed_at_ms, level_awarded, \
                  rubric_snapshot_json, created_at_ms) \
                 VALUES (?1, ?2, 'estimate', 'Initial estimate', 500, 3, '[]', 500)",
                params![assessment_id, entity_id_to_db(EntityId::from_u128(1))],
            )
            .expect("insert assessment");
        assert_eq!(
            latest_assessment_at(&connection, EntityId::from_u128(1)).expect("latest"),
            Some(500)
        );

        connection
            .execute(
                "UPDATE assessments \
                 SET is_voided = 1, void_reason = 'Superseded', voided_at_ms = 600 \
                 WHERE id = ?1",
                params![assessment_id],
            )
            .expect("void assessment");
        assert_eq!(
            latest_assessment_at(&connection, EntityId::from_u128(1)).expect("latest"),
            None
        );
    }

    #[test]
    fn attribute_and_relation_queries_include_archived_rows() {
        let (_temp, connection) = migrated_connection();
        attribute_repo::insert(
            &connection,
            &attribute(10, "Craft", AttributeStatus::Active),
        )
        .expect("active attribute");
        attribute_repo::insert(
            &connection,
            &attribute(11, "Retired", AttributeStatus::Archived),
        )
        .expect("archived attribute");
        insert(&connection, &competency(20, "Drafting")).expect("first");
        insert(&connection, &competency(21, "Editing")).expect("second");

        attribute_repo::link_competency(
            &connection,
            EntityId::from_u128(10),
            EntityId::from_u128(20),
            5,
        )
        .expect("link to active");
        attribute_repo::link_competency(
            &connection,
            EntityId::from_u128(11),
            EntityId::from_u128(20),
            5,
        )
        .expect("link to archived");
        attribute_repo::link_competency(
            &connection,
            EntityId::from_u128(10),
            EntityId::from_u128(21),
            5,
        )
        .expect("link second");

        assert_eq!(
            summaries_for_attribute(&connection, EntityId::from_u128(10))
                .expect("summaries")
                .len(),
            2
        );
        assert_eq!(
            attributes_for_competency(&connection, EntityId::from_u128(20))
                .expect("attributes")
                .len(),
            2
        );

        let relation = CompetencyRelation {
            source_id: EntityId::from_u128(20),
            target_id: EntityId::from_u128(21),
            relation_type: CompetencyRelationType::Prerequisite,
            created_at_ms: 5,
        };
        insert_relation(&connection, &relation).expect("insert relation");
        insert_relation(&connection, &relation).expect("duplicate relation is ignored");

        let outgoing = related_for(&connection, EntityId::from_u128(20)).expect("outgoing");
        assert_eq!(outgoing.len(), 1);
        assert_eq!(outgoing[0].competency_id, EntityId::from_u128(21));
        assert_eq!(outgoing[0].direction, RelationDirection::Outgoing);

        let incoming = related_for(&connection, EntityId::from_u128(21)).expect("incoming");
        assert_eq!(incoming.len(), 1);
        assert_eq!(incoming[0].competency_id, EntityId::from_u128(20));
        assert_eq!(incoming[0].direction, RelationDirection::Incoming);

        delete_relation(
            &connection,
            EntityId::from_u128(20),
            EntityId::from_u128(21),
            CompetencyRelationType::Prerequisite,
        )
        .expect("delete relation");
        assert!(
            related_for(&connection, EntityId::from_u128(20))
                .expect("related")
                .is_empty()
        );
    }
}

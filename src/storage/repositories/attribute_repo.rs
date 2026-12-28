use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::attribute::{Attribute, AttributeFilter, AttributeSort, AttributeSummary};
use crate::domain::enums::{AttributeStatus, StatusFilter};
use crate::domain::ids::EntityId;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, attribute: &Attribute) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO attributes \
             (id, name, description, status, sort_order, created_at_ms, updated_at_ms, archived_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entity_id_to_db(attribute.id),
                attribute.name,
                attribute.description,
                attribute.status.as_db_value(),
                attribute.sort_order,
                attribute.created_at_ms,
                attribute.updated_at_ms,
                attribute.archived_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, attribute: &Attribute) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE attributes \
             SET name = ?2, description = ?3, sort_order = ?4, updated_at_ms = ?5 \
             WHERE id = ?1",
            params![
                entity_id_to_db(attribute.id),
                attribute.name,
                attribute.description,
                attribute.sort_order,
                attribute.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "attribute",
            id: attribute.id.to_string(),
        });
    }
    Ok(())
}

pub fn set_status(
    connection: &Connection,
    id: EntityId,
    status: AttributeStatus,
    updated_at_ms: i64,
    archived_at_ms: Option<i64>,
) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE attributes \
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
            entity: "attribute",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Attribute>, AppError> {
    connection
        .query_row(
            "SELECT id, name, description, status, sort_order, created_at_ms, updated_at_ms, archived_at_ms \
             FROM attributes WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_attribute,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list(
    connection: &Connection,
    filter: &AttributeFilter,
    sort: AttributeSort,
) -> Result<Vec<AttributeSummary>, AppError> {
    let status_clause = match filter.status {
        StatusFilter::Active => "a.status = 'active'",
        StatusFilter::All => "1 = 1",
        StatusFilter::Archived => "a.status = 'archived'",
    };
    let order_clause = match sort {
        AttributeSort::Name => "a.name COLLATE NOCASE ASC, a.id ASC",
        AttributeSort::Manual => "a.sort_order ASC, a.name COLLATE NOCASE ASC, a.id ASC",
    };
    let sql = format!(
        "SELECT a.id, a.name, a.description, a.status, a.sort_order, \
                a.created_at_ms, a.updated_at_ms, a.archived_at_ms, \
                (SELECT COUNT(*) FROM attribute_competencies ac WHERE ac.attribute_id = a.id) \
         FROM attributes a \
         WHERE {status_clause} \
           AND (?1 = '' OR instr(lower(a.name), lower(?1)) > 0) \
         ORDER BY {order_clause}"
    );
    let search = filter.search.trim();
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![search], map_attribute_summary)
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
            "SELECT COUNT(*) FROM attributes \
             WHERE name = ?1 COLLATE NOCASE AND (?2 IS NULL OR id <> ?2)",
            params![name.trim(), excluding.map(entity_id_to_db)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

pub fn replace_competencies(
    connection: &Connection,
    attribute_id: EntityId,
    competency_ids: &[EntityId],
    created_at_ms: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM attribute_competencies WHERE attribute_id = ?1",
            params![entity_id_to_db(attribute_id)],
        )
        .map_err(map_sqlite_error)?;
    for competency_id in competency_ids {
        link_competency(connection, attribute_id, *competency_id, created_at_ms)?;
    }
    Ok(())
}

pub fn link_competency(
    connection: &Connection,
    attribute_id: EntityId,
    competency_id: EntityId,
    created_at_ms: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO attribute_competencies \
             (attribute_id, competency_id, created_at_ms) VALUES (?1, ?2, ?3)",
            params![
                entity_id_to_db(attribute_id),
                entity_id_to_db(competency_id),
                created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_competency(
    connection: &Connection,
    attribute_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM attribute_competencies \
             WHERE attribute_id = ?1 AND competency_id = ?2",
            params![
                entity_id_to_db(attribute_id),
                entity_id_to_db(competency_id),
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn linked_competency_ids(
    connection: &Connection,
    attribute_id: EntityId,
) -> Result<Vec<EntityId>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT competency_id FROM attribute_competencies \
             WHERE attribute_id = ?1 ORDER BY competency_id",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(attribute_id)], |row| {
            row.get::<_, String>(0)
        })
        .map_err(map_sqlite_error)?;
    rows.map(|row| {
        let value = row.map_err(map_sqlite_error)?;
        parse_entity_id(&value, "attribute competency link")
    })
    .collect()
}

pub(crate) fn map_attribute(row: &rusqlite::Row<'_>) -> rusqlite::Result<Attribute> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(Attribute {
        id: parse_entity_id(&id, "attribute").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        status: AttributeStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(error.into()))?,
        sort_order: row.get(4)?,
        created_at_ms: row.get(5)?,
        updated_at_ms: row.get(6)?,
        archived_at_ms: row.get(7)?,
    })
}

fn map_attribute_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<AttributeSummary> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(AttributeSummary {
        id: parse_entity_id(&id, "attribute").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        status: AttributeStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(error.into()))?,
        sort_order: row.get(4)?,
        created_at_ms: row.get(5)?,
        updated_at_ms: row.get(6)?,
        archived_at_ms: row.get(7)?,
        linked_competency_count: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::competency::{Competency, DEFAULT_RUBRIC_JSON};
    use crate::domain::enums::CompetencyStatus;
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;
    use crate::storage::repositories::competency_repo;
    use tempfile::TempDir;

    fn migrated_connection() -> (TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("repo.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    fn attribute(id: u128, name: &str, sort_order: i64) -> Attribute {
        Attribute {
            id: EntityId::from_u128(id),
            name: name.to_owned(),
            description: None,
            status: AttributeStatus::Active,
            sort_order,
            created_at_ms: 1,
            updated_at_ms: 1,
            archived_at_ms: None,
        }
    }

    fn competency(id: u128, name: &str) -> Competency {
        Competency {
            id: EntityId::from_u128(id),
            name: name.to_owned(),
            description: None,
            status: CompetencyStatus::Active,
            rubric_json: DEFAULT_RUBRIC_JSON.to_owned(),
            created_at_ms: 1,
            updated_at_ms: 1,
            archived_at_ms: None,
        }
    }

    #[test]
    fn rows_round_trip_and_listing_honours_filters_and_sorting() {
        let (_temp, connection) = migrated_connection();
        insert(&connection, &attribute(1, "Beta", 2)).expect("insert beta");
        insert(&connection, &attribute(2, "Alpha", 1)).expect("insert alpha");
        insert(&connection, &attribute(3, "Gamma", 0)).expect("insert gamma");
        set_status(
            &connection,
            EntityId::from_u128(3),
            AttributeStatus::Archived,
            2,
            Some(2),
        )
        .expect("archive gamma");

        let found = find_by_id(&connection, EntityId::from_u128(1))
            .expect("find")
            .expect("present");
        assert_eq!(found.name, "Beta");

        let mut updated = found;
        updated.name = "Zeta".to_owned();
        updated.updated_at_ms = 3;
        update(&connection, &updated).expect("update");

        let active = list(
            &connection,
            &AttributeFilter::default(),
            AttributeSort::Name,
        )
        .expect("active list");
        let names: Vec<&str> = active.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Zeta"]);

        let manual = list(
            &connection,
            &AttributeFilter::default(),
            AttributeSort::Manual,
        )
        .expect("manual list");
        let names: Vec<&str> = manual.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Zeta"]);

        let archived = list(
            &connection,
            &AttributeFilter {
                status: StatusFilter::Archived,
                search: String::new(),
            },
            AttributeSort::Name,
        )
        .expect("archived list");
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].name, "Gamma");

        let all = list(
            &connection,
            &AttributeFilter {
                status: StatusFilter::All,
                search: "a".to_owned(),
            },
            AttributeSort::Name,
        )
        .expect("all list");
        assert_eq!(all.len(), 3);

        assert!(name_exists(&connection, "ZETA", None).expect("exists"));
        assert!(!name_exists(&connection, "Zeta", Some(EntityId::from_u128(1))).expect("excluded"));
        assert!(name_exists(&connection, "Gamma", None).expect("archived name"));
    }

    #[test]
    fn competency_links_are_idempotent_and_replaceable() {
        let (_temp, connection) = migrated_connection();
        let attribute_id = EntityId::from_u128(10);
        insert(&connection, &attribute(10, "Craft", 0)).expect("attribute");
        competency_repo::insert(&connection, &competency(20, "Drafting")).expect("first");
        competency_repo::insert(&connection, &competency(21, "Editing")).expect("second");

        link_competency(&connection, attribute_id, EntityId::from_u128(20), 5).expect("link once");
        link_competency(&connection, attribute_id, EntityId::from_u128(20), 6).expect("link twice");
        assert_eq!(
            linked_competency_ids(&connection, attribute_id).expect("links"),
            vec![EntityId::from_u128(20)]
        );

        replace_competencies(
            &connection,
            attribute_id,
            &[
                EntityId::from_u128(21),
                EntityId::from_u128(20),
                EntityId::from_u128(21),
            ],
            7,
        )
        .expect("replace");
        assert_eq!(
            linked_competency_ids(&connection, attribute_id).expect("links"),
            vec![EntityId::from_u128(20), EntityId::from_u128(21)]
        );

        unlink_competency(&connection, attribute_id, EntityId::from_u128(20)).expect("unlink");
        assert_eq!(
            linked_competency_ids(&connection, attribute_id).expect("links"),
            vec![EntityId::from_u128(21)]
        );

        replace_competencies(&connection, attribute_id, &[], 8).expect("clear");
        assert!(
            linked_competency_ids(&connection, attribute_id)
                .expect("links")
                .is_empty()
        );
    }

    #[test]
    fn missing_rows_are_reported_by_mutations() {
        let (_temp, connection) = migrated_connection();
        let missing = EntityId::from_u128(99);

        assert!(matches!(
            set_status(&connection, missing, AttributeStatus::Archived, 2, Some(2)),
            Err(AppError::NotFound {
                entity: "attribute",
                ..
            })
        ));

        let mut absent = attribute(99, "Absent", 0);
        absent.updated_at_ms = 2;
        assert!(matches!(
            update(&connection, &absent),
            Err(AppError::NotFound {
                entity: "attribute",
                ..
            })
        ));
    }
}

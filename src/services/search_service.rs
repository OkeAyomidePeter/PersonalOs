use rusqlite::Connection;

use crate::errors::AppError;
use crate::storage::repositories::search_repo::{self, SearchEntityType, SearchHit};

pub fn search_records(
    connection: &Connection,
    query: &str,
    entity_types: &[SearchEntityType],
    include_archived: bool,
    limit: usize,
) -> Result<Vec<SearchHit>, AppError> {
    search_repo::search_records(connection, query, entity_types, include_archived, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attribute::NewAttribute;
    use crate::domain::competency::NewCompetency;
    use crate::domain::enums::CompetencyStatus;
    use crate::infrastructure::clock::FixedClock;
    use crate::services::{attribute_service, competency_service};
    use crate::storage::connection::open_database;
    use crate::storage::migrations::apply_pending_migrations;

    fn migrated_connection() -> (tempfile::TempDir, Connection) {
        let temp = tempfile::tempdir().expect("temp dir");
        let mut connection =
            open_database(&temp.path().join("test.sqlite3")).expect("open database");
        apply_pending_migrations(&mut connection, 1_000).expect("migrate");
        (temp, connection)
    }

    #[test]
    fn empty_and_whitespace_queries_return_no_hits() {
        let (_temp, conn) = migrated_connection();
        let clock = FixedClock::from_millis(2_000);
        attribute_service::create_attribute(
            &conn,
            NewAttribute {
                name: "Focus".to_owned(),
                description: None,
            },
            &clock,
        )
        .expect("attr");

        assert!(
            search_records(&conn, "", &[], false, 20)
                .expect("empty")
                .is_empty()
        );
        assert!(
            search_records(&conn, "   \t  ", &[], false, 20)
                .expect("ws")
                .is_empty()
        );
    }

    #[test]
    fn wildcard_characters_are_escaped_and_archived_filtered() {
        let (_temp, conn) = migrated_connection();
        let clock = FixedClock::from_millis(2_000);

        let a1 = attribute_service::create_attribute(
            &conn,
            NewAttribute {
                name: "100% Focus_Test\\1".to_owned(),
                description: None,
            },
            &clock,
        )
        .expect("attr 1");
        let a2 = attribute_service::create_attribute(
            &conn,
            NewAttribute {
                name: "1000 FocusXTestY1".to_owned(),
                description: None,
            },
            &clock,
        )
        .expect("attr 2");
        competency_service::create_competency(
            &conn,
            NewCompetency {
                name: "100% Focus_Test\\1".to_owned(),
                description: None,
                status: CompetencyStatus::Active,
            },
            &clock,
        )
        .expect("comp");

        // Literal % and _ should only match a1 and the competency, not a2
        let hits = search_records(&conn, "100% Focus_Test\\1", &[], false, 20).expect("search");
        assert_eq!(hits.len(), 2);
        assert!(
            hits.iter()
                .any(|h| h.entity_type == SearchEntityType::Attribute && h.id == a1.id)
        );
        assert!(
            hits.iter()
                .any(|h| h.entity_type == SearchEntityType::Competency)
        );
        assert!(!hits.iter().any(|h| h.id == a2.id));

        // Archive a1 -> omitted by default, shown when include_archived is true
        attribute_service::archive_attribute(&conn, a1.id, &clock).expect("archive");
        let active_hits = search_records(&conn, "100%", &[], false, 20).expect("active only");
        assert_eq!(active_hits.len(), 1);
        assert_eq!(active_hits[0].entity_type, SearchEntityType::Competency);

        let all_hits = search_records(&conn, "100%", &[], true, 20).expect("with archived");
        assert_eq!(all_hits.len(), 2);

        // Bounded limit
        let bounded = search_records(&conn, "100%", &[], true, 1).expect("bounded");
        assert_eq!(bounded.len(), 1);
    }
}

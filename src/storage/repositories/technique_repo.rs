use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{TechniqueStatus, TechniqueTrialOutcome};
use crate::domain::ids::EntityId;
use crate::domain::technique::{
    Technique, TechniqueDetail, TechniqueFilter, TechniqueSort, TechniqueSummary, TechniqueTrial,
};
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;

use super::{entity_id_to_db, parse_entity_id, to_sql_error};

pub fn insert(connection: &Connection, technique: &Technique) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT INTO techniques \
             (id, name, description, procedure_md, source_label, source_uri, \
              status, created_at_ms, updated_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entity_id_to_db(technique.id),
                technique.name,
                technique.description,
                technique.procedure_md,
                technique.source_label,
                technique.source_uri,
                technique.status.as_db_value(),
                technique.created_at_ms,
                technique.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn update(connection: &Connection, technique: &Technique) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE techniques \
             SET name = ?2, description = ?3, procedure_md = ?4, \
                 source_label = ?5, source_uri = ?6, updated_at_ms = ?7 \
             WHERE id = ?1",
            params![
                entity_id_to_db(technique.id),
                technique.name,
                technique.description,
                technique.procedure_md,
                technique.source_label,
                technique.source_uri,
                technique.updated_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "technique",
            id: technique.id.to_string(),
        });
    }
    Ok(())
}

pub fn set_status(
    connection: &Connection,
    id: EntityId,
    status: TechniqueStatus,
    updated_at_ms: i64,
) -> Result<(), AppError> {
    let changed = connection
        .execute(
            "UPDATE techniques SET status = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![entity_id_to_db(id), status.as_db_value(), updated_at_ms],
        )
        .map_err(map_sqlite_error)?;
    if changed == 0 {
        return Err(AppError::NotFound {
            entity: "technique",
            id: id.to_string(),
        });
    }
    Ok(())
}

pub fn find_by_id(connection: &Connection, id: EntityId) -> Result<Option<Technique>, AppError> {
    connection
        .query_row(
            "SELECT id, name, description, procedure_md, source_label, source_uri, \
                    status, created_at_ms, updated_at_ms \
             FROM techniques WHERE id = ?1",
            params![entity_id_to_db(id)],
            map_technique,
        )
        .optional()
        .map_err(map_sqlite_error)
}

pub fn list(
    connection: &Connection,
    filter: &TechniqueFilter,
    sort: TechniqueSort,
) -> Result<Vec<TechniqueSummary>, AppError> {
    let status_clause = match filter.status {
        Some(TechniqueStatus::Proposed) => "t.status = 'proposed'",
        Some(TechniqueStatus::Testing) => "t.status = 'testing'",
        Some(TechniqueStatus::Adopted) => "t.status = 'adopted'",
        Some(TechniqueStatus::Rejected) => "t.status = 'rejected'",
        Some(TechniqueStatus::Retired) => "t.status = 'retired'",
        None => "t.status NOT IN ('rejected', 'retired')",
    };
    let mut values: Vec<String> = vec![filter.search.trim().to_owned()];
    let competency_clause = if filter.competency_ids.is_empty() {
        String::new()
    } else {
        let placeholders = (0..filter.competency_ids.len())
            .map(|index| format!("?{}", index + 2))
            .collect::<Vec<_>>()
            .join(", ");
        values.extend(filter.competency_ids.iter().map(|id| entity_id_to_db(*id)));
        format!(
            "AND EXISTS (SELECT 1 FROM technique_competencies tc \
             WHERE tc.technique_id = t.id AND tc.competency_id IN ({placeholders}))"
        )
    };
    let order_clause = match sort {
        TechniqueSort::Name => "t.name COLLATE NOCASE ASC, t.id ASC",
        TechniqueSort::LastTrial => {
            "(SELECT MAX(tr.trial_at_ms) FROM technique_trials tr WHERE tr.technique_id = t.id) DESC, \
             t.name COLLATE NOCASE ASC, t.id ASC"
        }
        TechniqueSort::LatestUpdate => "t.updated_at_ms DESC, t.name COLLATE NOCASE ASC, t.id ASC",
    };
    let sql = format!(
        "SELECT t.id, t.name, t.description, t.status, t.created_at_ms, t.updated_at_ms, \
                (SELECT COUNT(*) FROM technique_competencies tc WHERE tc.technique_id = t.id), \
                (SELECT COUNT(*) FROM technique_trials tr WHERE tr.technique_id = t.id), \
                (SELECT MAX(tr.trial_at_ms) FROM technique_trials tr WHERE tr.technique_id = t.id) \
         FROM techniques t \
         WHERE {status_clause} \
           AND (?1 = '' OR instr(lower(t.name), lower(?1)) > 0 \
                       OR instr(lower(coalesce(t.description, '')), lower(?1)) > 0) \
           {competency_clause} \
         ORDER BY {order_clause}"
    );
    let mut statement = connection.prepare(&sql).map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params_from_iter(values.iter()), map_summary)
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
            "SELECT COUNT(*) FROM techniques \
             WHERE name = ?1 COLLATE NOCASE AND (?2 IS NULL OR id <> ?2)",
            params![name.trim(), excluding.map(entity_id_to_db)],
            |row| row.get(0),
        )
        .map_err(map_sqlite_error)?;
    Ok(count > 0)
}

pub fn link_competency(
    connection: &Connection,
    technique_id: EntityId,
    competency_id: EntityId,
    created_at_ms: i64,
) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO technique_competencies \
             (technique_id, competency_id, created_at_ms) VALUES (?1, ?2, ?3)",
            params![
                entity_id_to_db(technique_id),
                entity_id_to_db(competency_id),
                created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_competency(
    connection: &Connection,
    technique_id: EntityId,
    competency_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM technique_competencies \
             WHERE technique_id = ?1 AND competency_id = ?2",
            params![
                entity_id_to_db(technique_id),
                entity_id_to_db(competency_id),
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn unlink_all_competencies(
    connection: &Connection,
    technique_id: EntityId,
) -> Result<(), AppError> {
    connection
        .execute(
            "DELETE FROM technique_competencies WHERE technique_id = ?1",
            params![entity_id_to_db(technique_id)],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn competencies_for(
    connection: &Connection,
    technique_id: EntityId,
) -> Result<Vec<CompetencySummary>, AppError> {
    crate::storage::repositories::competency_repo::summaries_for_technique(connection, technique_id)
}

pub fn insert_trial(connection: &Connection, trial: &TechniqueTrial) -> Result<(), AppError> {
    connection
        .execute(
            "INSERT OR IGNORE INTO technique_trials \
             (id, technique_id, trial_at_ms, context, outcome, notes, created_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entity_id_to_db(trial.id),
                entity_id_to_db(trial.technique_id),
                trial.trial_at_ms,
                trial.context,
                trial.outcome.as_db_value(),
                trial.notes,
                trial.created_at_ms,
            ],
        )
        .map_err(map_sqlite_error)?;
    Ok(())
}

pub fn trials_for(
    connection: &Connection,
    technique_id: EntityId,
) -> Result<Vec<TechniqueTrial>, AppError> {
    let mut statement = connection
        .prepare(
            "SELECT id, technique_id, trial_at_ms, context, outcome, notes, created_at_ms \
             FROM technique_trials WHERE technique_id = ?1 \
             ORDER BY trial_at_ms DESC, created_at_ms DESC, id ASC",
        )
        .map_err(map_sqlite_error)?;
    let rows = statement
        .query_map(params![entity_id_to_db(technique_id)], |row| {
            let id: String = row.get(0)?;
            let technique: String = row.get(1)?;
            let outcome: String = row.get(4)?;
            Ok(TechniqueTrial {
                id: parse_entity_id(&id, "technique trial").map_err(to_sql_error)?,
                technique_id: parse_entity_id(&technique, "technique").map_err(to_sql_error)?,
                trial_at_ms: row.get(2)?,
                context: row.get(3)?,
                outcome: TechniqueTrialOutcome::from_db_value(&outcome)
                    .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
                notes: row.get(5)?,
                created_at_ms: row.get(6)?,
            })
        })
        .map_err(map_sqlite_error)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(map_sqlite_error)
}

pub fn detail(connection: &Connection, technique: Technique) -> Result<TechniqueDetail, AppError> {
    let id = technique.id;
    Ok(TechniqueDetail {
        technique,
        competencies: competencies_for(connection, id)?,
        trials: trials_for(connection, id)?,
    })
}

fn map_technique(row: &rusqlite::Row<'_>) -> Result<Technique, rusqlite::Error> {
    let id: String = row.get(0)?;
    let status: String = row.get(6)?;
    Ok(Technique {
        id: parse_entity_id(&id, "technique").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        procedure_md: row.get(3)?,
        source_label: row.get(4)?,
        source_uri: row.get(5)?,
        status: TechniqueStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        created_at_ms: row.get(7)?,
        updated_at_ms: row.get(8)?,
    })
}

fn map_summary(row: &rusqlite::Row<'_>) -> Result<TechniqueSummary, rusqlite::Error> {
    let id: String = row.get(0)?;
    let status: String = row.get(3)?;
    Ok(TechniqueSummary {
        id: parse_entity_id(&id, "technique").map_err(to_sql_error)?,
        name: row.get(1)?,
        description: row.get(2)?,
        status: TechniqueStatus::from_db_value(&status)
            .map_err(|error| to_sql_error(crate::errors::AppError::DataFormat(error)))?,
        created_at_ms: row.get(4)?,
        updated_at_ms: row.get(5)?,
        linked_competency_count: row.get(6)?,
        trial_count: row.get(7)?,
        last_trial_at_ms: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::enums::CompetencyStatus;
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

    fn technique(id: u128, name: &str, status: TechniqueStatus) -> Technique {
        Technique {
            id: EntityId::from_u128(id),
            name: name.to_owned(),
            description: None,
            procedure_md: None,
            source_label: None,
            source_uri: None,
            status,
            created_at_ms: 1,
            updated_at_ms: 1,
        }
    }

    fn trial(
        id: u128,
        technique_id: EntityId,
        at_ms: i64,
        outcome: TechniqueTrialOutcome,
    ) -> TechniqueTrial {
        TechniqueTrial {
            id: EntityId::from_u128(id),
            technique_id,
            trial_at_ms: at_ms,
            context: None,
            outcome,
            notes: None,
            created_at_ms: 1,
        }
    }

    #[test]
    fn rows_round_trip_and_listing_honours_lifecycle_and_search() {
        let (_temp, connection) = migrated_connection();
        insert(
            &connection,
            &technique(1, "Pomodoro", TechniqueStatus::Testing),
        )
        .expect("testing");
        insert(
            &connection,
            &technique(2, "Time blocking", TechniqueStatus::Proposed),
        )
        .expect("proposed");
        insert(
            &connection,
            &technique(3, "Old loop", TechniqueStatus::Retired),
        )
        .expect("retired");

        let mut found = find_by_id(&connection, EntityId::from_u128(1))
            .expect("find")
            .expect("present");
        found.description = Some("Short focused intervals".to_owned());
        found.updated_at_ms = 3;
        update(&connection, &found).expect("update");

        let active = list(
            &connection,
            &TechniqueFilter::default(),
            TechniqueSort::Name,
        )
        .expect("active list");
        let names: Vec<&str> = active.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Pomodoro", "Time blocking"]);

        let rejected = list(
            &connection,
            &TechniqueFilter {
                status: Some(TechniqueStatus::Retired),
                ..TechniqueFilter::default()
            },
            TechniqueSort::Name,
        )
        .expect("retired list");
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].name, "Old loop");

        let searched = list(
            &connection,
            &TechniqueFilter {
                search: "focused intervals".to_owned(),
                ..TechniqueFilter::default()
            },
            TechniqueSort::Name,
        )
        .expect("description search");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].name, "Pomodoro");

        assert!(name_exists(&connection, "POMODORO", None).expect("exists"));
        assert!(
            !name_exists(&connection, "Pomodoro", Some(EntityId::from_u128(1))).expect("excluded")
        );

        set_status(
            &connection,
            EntityId::from_u128(2),
            TechniqueStatus::Adopted,
            4,
        )
        .expect("adopt");
        assert_eq!(
            find_by_id(&connection, EntityId::from_u128(2))
                .expect("find")
                .expect("present")
                .status,
            TechniqueStatus::Adopted
        );
    }

    #[test]
    fn links_and_trials_append_without_duplicates_and_feed_summaries() {
        let (_temp, connection) = migrated_connection();
        let technique_id = EntityId::from_u128(1);
        insert(
            &connection,
            &technique(1, "Review loop", TechniqueStatus::Testing),
        )
        .expect("technique");

        let clock = FixedClock::from_millis(500);
        let competency = crate::domain::competency::Competency {
            id: EntityId::from_u128(20),
            name: "Writing".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
            rubric_json: crate::domain::competency::DEFAULT_RUBRIC_JSON.to_owned(),
            created_at_ms: clock.now_ms(),
            updated_at_ms: clock.now_ms(),
            archived_at_ms: None,
        };
        crate::storage::repositories::competency_repo::insert(&connection, &competency)
            .expect("competency");
        for _ in 0..2 {
            link_competency(&connection, technique_id, competency.id, 5).expect("link");
        }
        assert_eq!(
            competencies_for(&connection, technique_id)
                .expect("competencies")
                .len(),
            1
        );
        let linked = list(
            &connection,
            &TechniqueFilter {
                competency_ids: vec![competency.id],
                ..TechniqueFilter::default()
            },
            TechniqueSort::Name,
        )
        .expect("linked filter");
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].linked_competency_count, 1);

        let first = trial(10, technique_id, 900, TechniqueTrialOutcome::Worked);
        let second = trial(11, technique_id, 700, TechniqueTrialOutcome::Mixed);
        insert_trial(&connection, &first).expect("first trial");
        insert_trial(&connection, &first).expect("duplicate ignored");
        insert_trial(&connection, &second).expect("second trial");

        let trials = trials_for(&connection, technique_id).expect("trials");
        assert_eq!(trials.len(), 2);
        assert_eq!(trials[0].id, first.id);
        assert_eq!(trials[1].id, second.id);

        let summaries = list(
            &connection,
            &TechniqueFilter::default(),
            TechniqueSort::LastTrial,
        )
        .expect("summaries");
        assert_eq!(summaries[0].trial_count, 2);
        assert_eq!(summaries[0].last_trial_at_ms, Some(900));

        unlink_competency(&connection, technique_id, competency.id).expect("unlink");
        assert!(
            competencies_for(&connection, technique_id)
                .expect("competencies")
                .is_empty()
        );
    }

    #[test]
    fn missing_rows_are_reported_by_mutations() {
        let (_temp, connection) = migrated_connection();
        let missing = EntityId::from_u128(99);
        assert!(matches!(
            set_status(&connection, missing, TechniqueStatus::Adopted, 2),
            Err(AppError::NotFound { .. })
        ));
        let mut absent = technique(99, "Absent", TechniqueStatus::Proposed);
        absent.updated_at_ms = 2;
        assert!(matches!(
            update(&connection, &absent),
            Err(AppError::NotFound { .. })
        ));
    }
}

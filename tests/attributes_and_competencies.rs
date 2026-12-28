mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::attribute::{
    AttributeFilter, AttributeSort, NewAttribute, UpdateAttribute,
};
use personal_os::domain::competency::{
    CompetencyFilter, CompetencySort, NewCompetency, UpdateCompetency,
};
use personal_os::domain::enums::{
    AttributeStatus, CompetencyRelationType, CompetencyStatus, StatusFilter,
};
use personal_os::errors::{AppError, DataFormatError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{attribute_service, competency_service};
use personal_os::storage::repositories::attribute_repo;

fn create_attribute(
    db: &TestDb,
    clock: &FixedClock,
    name: &str,
) -> personal_os::domain::attribute::Attribute {
    attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: name.to_owned(),
            description: None,
        },
        clock,
    )
    .expect("create attribute")
}

fn create_competency(
    db: &TestDb,
    clock: &FixedClock,
    name: &str,
) -> personal_os::domain::competency::Competency {
    competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: name.to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        clock,
    )
    .expect("create competency")
}

#[test]
fn e2e_02_capability_lifecycle_persists_across_restart() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    let attribute = create_attribute(&db, &clock, "Communication");
    clock.advance_millis(1_000);
    let first = create_competency(&db, &clock, "Explaining ideas");
    clock.advance_millis(1_000);
    let second = create_competency(&db, &clock, "Active listening");

    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[first.id, second.id],
        &clock,
    )
    .expect("link competency to attribute");

    clock.advance_millis(1_000);
    competency_service::add_relation(
        db.conn(),
        first.id,
        second.id,
        CompetencyRelationType::Prerequisite,
        &clock,
    )
    .expect("add prerequisite relation");

    db.reopen();

    let attribute_detail =
        attribute_service::get_attribute(db.conn(), attribute.id).expect("attribute detail");
    assert_eq!(attribute_detail.attribute.name, "Communication");
    assert_eq!(attribute_detail.competencies.len(), 2);
    assert_eq!(
        attribute_detail
            .competencies
            .iter()
            .filter(|competency| competency.displayed_level.is_unassessed())
            .count(),
        2
    );

    let competency_detail =
        competency_service::get_competency_detail(db.conn(), first.id).expect("competency detail");
    assert_eq!(competency_detail.attributes.len(), 1);
    assert_eq!(competency_detail.last_assessed_at_ms, None);
    assert_eq!(competency_detail.related.len(), 1);
    assert_eq!(
        competency_detail.related[0].relation_type,
        CompetencyRelationType::Prerequisite
    );
    assert_eq!(
        competency_detail.related[0].direction,
        personal_os::domain::enums::RelationDirection::Outgoing
    );

    let archived = attribute_service::archive_attribute(db.conn(), attribute.id, &clock)
        .expect("archive attribute");
    assert_eq!(archived.status, AttributeStatus::Archived);

    let active = attribute_service::list_attributes(
        db.conn(),
        AttributeFilter::default(),
        AttributeSort::Name,
    )
    .expect("active attributes");
    assert!(active.is_empty());

    let competency_after_archive = competency_service::get_competency_detail(db.conn(), first.id)
        .expect("competency remains after attribute archive");
    assert_eq!(competency_after_archive.attributes.len(), 1);
    assert_eq!(
        competency_after_archive.attributes[0].status,
        AttributeStatus::Archived
    );

    attribute_service::restore_attribute(db.conn(), attribute.id, &clock).expect("restore");
    let detail =
        attribute_service::get_attribute(db.conn(), attribute.id).expect("restored detail");
    assert_eq!(detail.attribute.status, AttributeStatus::Active);
    assert_eq!(detail.competencies.len(), 2);
}

#[test]
fn unknown_competency_rolls_back_whole_link_replacement() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let attribute = create_attribute(&db, &clock, "Craft");
    let competency = create_competency(&db, &clock, "Drafting");

    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[competency.id],
        &clock,
    )
    .expect("initial link");

    let error = attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[competency.id, uuid::Uuid::new_v4()],
        &clock,
    )
    .expect_err("unknown competency must fail");
    assert!(matches!(
        error,
        AppError::NotFound {
            entity: "competency",
            ..
        }
    ));

    let detail = attribute_service::get_attribute(db.conn(), attribute.id).expect("detail");
    assert_eq!(detail.competencies.len(), 1);
    assert_eq!(detail.competencies[0].id, competency.id);
}

#[test]
fn link_replacement_deduplicates_and_clears_cleanly() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let attribute = create_attribute(&db, &clock, "Craft");
    let first = create_competency(&db, &clock, "Drafting");
    let second = create_competency(&db, &clock, "Editing");

    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[first.id, first.id, second.id],
        &clock,
    )
    .expect("link");
    assert_eq!(
        attribute_repo::linked_competency_ids(db.conn(), attribute.id)
            .expect("links")
            .len(),
        2
    );

    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[second.id, first.id],
        &clock,
    )
    .expect("repeat same set");
    assert_eq!(
        attribute_repo::linked_competency_ids(db.conn(), attribute.id)
            .expect("links")
            .len(),
        2
    );

    attribute_service::set_attribute_competencies(db.conn_mut(), attribute.id, &[], &clock)
        .expect("unlink all");
    assert!(
        attribute_repo::linked_competency_ids(db.conn(), attribute.id)
            .expect("links")
            .is_empty()
    );
}

#[test]
fn duplicating_a_name_is_allowed_but_reported() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let first = create_attribute(&db, &clock, "Health");

    assert!(attribute_service::attribute_name_exists(db.conn(), "HEALTH", None).expect("exists"));
    assert!(
        !attribute_service::attribute_name_exists(db.conn(), "Health", Some(first.id))
            .expect("own name is excluded")
    );

    create_attribute(&db, &clock, "health");
    assert!(attribute_service::attribute_name_exists(db.conn(), "HEALTH", None).expect("exists"));
    assert_eq!(db.count("attributes"), 2);

    create_competency(&db, &clock, "Focus");
    create_competency(&db, &clock, "focus");
    assert!(competency_service::competency_name_exists(db.conn(), "FOCUS", None).expect("exists"));
    assert_eq!(db.count("competencies"), 2);
}

#[test]
fn competency_update_archive_and_restore_rules_are_enforced() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let competency = create_competency(&db, &clock, "Writing");

    clock.advance_millis(500);
    let updated = competency_service::update_competency(
        db.conn(),
        competency.id,
        UpdateCompetency {
            name: "Long-form writing".to_owned(),
            description: Some("Essays and reports".to_owned()),
            status: CompetencyStatus::Maintenance,
        },
        &clock,
    )
    .expect("update");
    assert_eq!(updated.status, CompetencyStatus::Maintenance);
    assert_eq!(updated.updated_at_ms, NOW_MS + 500);

    competency_service::archive_competency(db.conn(), competency.id, &clock).expect("archive");
    let error = competency_service::update_competency(
        db.conn(),
        competency.id,
        UpdateCompetency {
            name: "Renamed".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect_err("archived competency is read-only");
    assert!(matches!(
        error,
        AppError::Validation(ValidationError::Conflict { .. })
    ));

    let restored =
        competency_service::restore_competency(db.conn(), competency.id, &clock).expect("restore");
    assert_eq!(restored.status, CompetencyStatus::Active);
}

#[test]
fn archived_attribute_is_read_only_until_restored() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let attribute = create_attribute(&db, &clock, "Health");
    attribute_service::archive_attribute(db.conn(), attribute.id, &clock).expect("archive");

    let error = attribute_service::update_attribute(
        db.conn(),
        attribute.id,
        UpdateAttribute {
            name: "Renamed".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect_err("archived attribute is read-only");
    assert!(matches!(
        error,
        AppError::Validation(ValidationError::Conflict { .. })
    ));
}

#[test]
fn symmetric_relations_are_stored_once_and_directed_relations_keep_direction() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let first = create_competency(&db, &clock, "Reading");
    let second = create_competency(&db, &clock, "Summarising");

    competency_service::add_relation(
        db.conn(),
        first.id,
        second.id,
        CompetencyRelationType::Related,
        &clock,
    )
    .expect("related");
    competency_service::add_relation(
        db.conn(),
        second.id,
        first.id,
        CompetencyRelationType::Related,
        &clock,
    )
    .expect("reverse related is idempotent");
    assert_eq!(db.count("competency_relations"), 1);

    let first_related =
        competency_service::get_competency_detail(db.conn(), first.id).expect("detail");
    let second_related =
        competency_service::get_competency_detail(db.conn(), second.id).expect("detail");
    assert_eq!(first_related.related.len(), 1);
    assert_eq!(second_related.related.len(), 1);

    competency_service::add_relation(
        db.conn(),
        first.id,
        second.id,
        CompetencyRelationType::Prerequisite,
        &clock,
    )
    .expect("directed");
    competency_service::add_relation(
        db.conn(),
        second.id,
        first.id,
        CompetencyRelationType::Prerequisite,
        &clock,
    )
    .expect("reverse directed is distinct");
    assert_eq!(db.count("competency_relations"), 3);

    competency_service::add_relation(
        db.conn(),
        first.id,
        second.id,
        CompetencyRelationType::Prerequisite,
        &clock,
    )
    .expect("duplicate prerequisite is idempotent");
    assert_eq!(db.count("competency_relations"), 3);

    let detail = competency_service::get_competency_detail(db.conn(), first.id).expect("detail");
    assert_eq!(detail.related.len(), 3);

    competency_service::remove_relation(
        db.conn(),
        second.id,
        first.id,
        CompetencyRelationType::Related,
    )
    .expect("remove canonicalized related");
    assert_eq!(db.count("competency_relations"), 2);
}

#[test]
fn self_relations_and_missing_records_are_rejected() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let competency = create_competency(&db, &clock, "Focus");
    let missing = uuid::Uuid::new_v4();

    let self_error = competency_service::add_relation(
        db.conn(),
        competency.id,
        competency.id,
        CompetencyRelationType::Related,
        &clock,
    )
    .expect_err("self relation");
    assert!(matches!(
        self_error,
        AppError::Validation(ValidationError::Conflict { .. })
    ));

    let missing_error = competency_service::add_relation(
        db.conn(),
        competency.id,
        missing,
        CompetencyRelationType::Prerequisite,
        &clock,
    )
    .expect_err("missing target");
    assert!(matches!(
        missing_error,
        AppError::NotFound {
            entity: "competency",
            ..
        }
    ));

    let missing_archive =
        attribute_service::archive_attribute(db.conn(), missing, &clock).expect_err("missing");
    assert!(matches!(
        missing_archive,
        AppError::NotFound {
            entity: "attribute",
            ..
        }
    ));
}

#[test]
fn list_filters_search_and_attribute_membership_work() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let craft = create_attribute(&db, &clock, "Craft");
    let craft_archived = create_attribute(&db, &clock, "100% focus");
    attribute_service::archive_attribute(db.conn(), craft_archived.id, &clock).expect("archive");

    let drafting = create_competency(&db, &clock, "Drafting");
    let editing = create_competency(&db, &clock, "Editing");
    create_competency(&db, &clock, "Unrelated");
    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        craft.id,
        &[drafting.id, editing.id],
        &clock,
    )
    .expect("link");

    let by_attribute = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            attribute_ids: vec![craft.id],
            ..CompetencyFilter::default()
        },
        CompetencySort::Name,
    )
    .expect("filter by attribute");
    assert_eq!(by_attribute.len(), 2);

    let search = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            search: "edit".to_owned(),
            ..CompetencyFilter::default()
        },
        CompetencySort::Name,
    )
    .expect("search");
    assert_eq!(search.len(), 1);
    assert_eq!(search[0].id, editing.id);

    let archived_attributes = attribute_service::list_attributes(
        db.conn(),
        AttributeFilter {
            status: StatusFilter::Archived,
            search: "100%".to_owned(),
        },
        AttributeSort::Name,
    )
    .expect("literal wildcard search");
    assert_eq!(archived_attributes.len(), 1);
    assert_eq!(archived_attributes[0].id, craft_archived.id);

    let all = attribute_service::list_attributes(
        db.conn(),
        AttributeFilter {
            status: StatusFilter::All,
            search: String::new(),
        },
        AttributeSort::Name,
    )
    .expect("all attributes");
    assert_eq!(all.len(), 2);
}

#[test]
fn invalid_persisted_status_is_reported_as_a_data_error() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    create_competency(&db, &clock, "Focus");
    db.conn()
        .pragma_update(None, "ignore_check_constraints", true)
        .expect("allow test value");
    db.conn()
        .execute(
            "UPDATE competencies SET status = 'paused' WHERE name = 'Focus'",
            [],
        )
        .expect("corrupt status");

    let error = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            status: StatusFilter::All,
            ..CompetencyFilter::default()
        },
        CompetencySort::Name,
    )
    .expect_err("unknown status");
    assert!(matches!(
        error,
        AppError::DataFormat(DataFormatError::UnknownEnum {
            kind: "competency status",
            ..
        })
    ));
}

#[test]
fn link_and_unlink_attribute_from_competency_are_idempotent() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let attribute = create_attribute(&db, &clock, "Craft");
    let competency = create_competency(&db, &clock, "Drafting");

    for _ in 0..2 {
        competency_service::link_attribute(db.conn(), competency.id, attribute.id, &clock)
            .expect("link");
    }
    assert_eq!(db.count("attribute_competencies"), 1);

    for _ in 0..2 {
        competency_service::unlink_attribute(db.conn(), competency.id, attribute.id)
            .expect("unlink");
    }
    assert_eq!(db.count("attribute_competencies"), 0);
}

#[test]
fn archived_competency_detail_preserves_links_and_archived_status() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let attribute = create_attribute(&db, &clock, "Craft");
    let competency = create_competency(&db, &clock, "Drafting");
    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[competency.id],
        &clock,
    )
    .expect("link");

    competency_service::archive_competency(db.conn(), competency.id, &clock)
        .expect("archive competency");

    let detail = competency_service::get_competency_detail(db.conn(), competency.id)
        .expect("archived detail");
    assert_eq!(detail.competency.status, CompetencyStatus::Archived);
    assert!(detail.competency.archived_at_ms.is_some());
    assert_eq!(detail.attributes.len(), 1);
    assert_eq!(detail.attributes[0].id, attribute.id);

    let archived = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            status: StatusFilter::Archived,
            ..CompetencyFilter::default()
        },
        CompetencySort::Name,
    )
    .expect("archived list");
    assert_eq!(archived.len(), 1);
    assert!(archived[0].displayed_level.is_unassessed());
}

#[test]
fn every_mutation_reports_missing_records() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let missing = uuid::Uuid::new_v4();

    let update_attribute = attribute_service::update_attribute(
        db.conn(),
        missing,
        UpdateAttribute {
            name: "Renamed".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect_err("missing attribute update");
    assert!(matches!(
        update_attribute,
        AppError::NotFound {
            entity: "attribute",
            ..
        }
    ));

    let restore_attribute =
        attribute_service::restore_attribute(db.conn(), missing, &clock).expect_err("missing");
    assert!(matches!(
        restore_attribute,
        AppError::NotFound {
            entity: "attribute",
            ..
        }
    ));

    let update_competency = competency_service::update_competency(
        db.conn(),
        missing,
        UpdateCompetency {
            name: "Renamed".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect_err("missing competency update");
    assert!(matches!(
        update_competency,
        AppError::NotFound {
            entity: "competency",
            ..
        }
    ));

    let restore_competency =
        competency_service::restore_competency(db.conn(), missing, &clock).expect_err("missing");
    assert!(matches!(
        restore_competency,
        AppError::NotFound {
            entity: "competency",
            ..
        }
    ));

    let replace_links =
        attribute_service::set_attribute_competencies(db.conn_mut(), missing, &[], &clock)
            .expect_err("missing attribute link replacement");
    assert!(matches!(
        replace_links,
        AppError::NotFound {
            entity: "attribute",
            ..
        }
    ));

    let link_attribute = competency_service::link_attribute(db.conn(), missing, missing, &clock)
        .expect_err("missing competency link");
    assert!(matches!(
        link_attribute,
        AppError::NotFound {
            entity: "competency",
            ..
        }
    ));
}

#[test]
fn multi_attribute_filter_unions_results_and_latest_update_sort_works() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let first_attribute = create_attribute(&db, &clock, "Craft");
    let second_attribute = create_attribute(&db, &clock, "Communication");

    clock.advance_millis(1_000);
    let alpha = create_competency(&db, &clock, "Alpha");
    clock.advance_millis(1_000);
    let beta = create_competency(&db, &clock, "Beta");
    create_competency(&db, &clock, "Gamma");

    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        first_attribute.id,
        &[alpha.id],
        &clock,
    )
    .expect("link alpha");
    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        second_attribute.id,
        &[beta.id],
        &clock,
    )
    .expect("link beta");

    let union = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            attribute_ids: vec![first_attribute.id, second_attribute.id, first_attribute.id],
            ..CompetencyFilter::default()
        },
        CompetencySort::Name,
    )
    .expect("union filter");
    assert_eq!(union.len(), 2);
    assert_eq!(union[0].id, alpha.id);
    assert_eq!(union[1].id, beta.id);

    clock.advance_millis(1_000);
    competency_service::update_competency(
        db.conn(),
        beta.id,
        UpdateCompetency {
            name: "Beta revised".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("touch beta later");

    let latest = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter {
            attribute_ids: vec![first_attribute.id, second_attribute.id],
            ..CompetencyFilter::default()
        },
        CompetencySort::LatestUpdate,
    )
    .expect("latest update sort");
    assert_eq!(latest[0].id, beta.id);
    assert_eq!(latest[1].id, alpha.id);
}

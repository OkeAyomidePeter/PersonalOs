mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::{CompetencyStatus, KnowledgeKind, KnowledgeStatus, StatusFilter};
use personal_os::domain::ids::{EntityId, new_entity_id};
use personal_os::domain::knowledge::{
    KnowledgeFilter, KnowledgeItem, KnowledgeSort, NewKnowledgeItem, UpdateKnowledgeItem,
};
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::competency_service;
use personal_os::services::knowledge_service;

fn draft(title: &str, kind: KnowledgeKind) -> NewKnowledgeItem {
    NewKnowledgeItem {
        title: title.to_owned(),
        kind,
        description: None,
        body_md: None,
        source_uri: None,
        local_file_path: None,
    }
}

fn competency(db: &TestDb, name: &str) -> EntityId {
    competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: name.to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &FixedClock::from_millis(NOW_MS),
    )
    .expect("create competency")
    .id
}

#[test]
fn create_edit_archive_restore_and_search_persist() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    let mut input = draft("  Systems thinking  ", KnowledgeKind::Discipline);
    input.description = Some("  A field of study  ".to_owned());
    input.body_md = Some("# Notes\n\nUser-written body.".to_owned());
    let created = knowledge_service::create_knowledge_item(db.conn(), input, &clock)
        .expect("create item")
        .value;
    assert_eq!(created.title, "Systems thinking");
    assert_eq!(created.description.as_deref(), Some("A field of study"));
    assert_eq!(created.status, KnowledgeStatus::Active);
    assert_eq!(created.created_at_ms, NOW_MS);

    let update = UpdateKnowledgeItem {
        title: "Systems thinking".to_owned(),
        kind: KnowledgeKind::Concept,
        description: Some("Reasoning about feedback and structure".to_owned()),
        body_md: None,
        source_uri: None,
        local_file_path: None,
    };
    clock.advance_millis(1_000);
    let updated = knowledge_service::update_knowledge_item(db.conn(), created.id, update, &clock)
        .expect("update item")
        .value;
    assert_eq!(updated.kind, KnowledgeKind::Concept);
    assert_eq!(updated.created_at_ms, NOW_MS);
    assert_eq!(updated.updated_at_ms, NOW_MS + 1_000);

    let found = knowledge_service::list_knowledge_items(
        db.conn(),
        &KnowledgeFilter {
            search: "feedback".to_owned(),
            ..KnowledgeFilter::default()
        },
        KnowledgeSort::Name,
    )
    .expect("search");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, created.id);

    knowledge_service::archive_knowledge_item(db.conn(), created.id, &clock).expect("archive");
    let archived = knowledge_service::get_knowledge_item(db.conn(), created.id).expect("get");
    assert!(archived.is_archived());
    assert_eq!(archived.archived_at_ms, Some(NOW_MS + 1_000));

    let visible = knowledge_service::list_knowledge_items(
        db.conn(),
        &KnowledgeFilter::default(),
        KnowledgeSort::Name,
    )
    .expect("active list");
    assert!(visible.is_empty());

    let all = knowledge_service::list_knowledge_items(
        db.conn(),
        &KnowledgeFilter {
            status: StatusFilter::All,
            ..KnowledgeFilter::default()
        },
        KnowledgeSort::LatestUpdate,
    )
    .expect("all list");
    assert_eq!(all.len(), 1);

    knowledge_service::restore_knowledge_item(db.conn(), created.id, &clock).expect("restore");
    assert!(
        !knowledge_service::get_knowledge_item(db.conn(), created.id)
            .expect("get")
            .is_archived()
    );

    db.reopen();
    assert_eq!(
        knowledge_service::get_knowledge_item(db.conn(), created.id)
            .expect("after restart")
            .title,
        "Systems thinking"
    );
}

#[test]
fn invalid_drafts_are_rejected_before_storage() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    let blank = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("  ", KnowledgeKind::Note),
        &clock,
    );
    assert!(matches!(
        blank,
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));

    let mut bad_uri = draft("Resource", KnowledgeKind::Resource);
    bad_uri.source_uri = Some("javascript:alert(1)".to_owned());
    assert!(matches!(
        knowledge_service::create_knowledge_item(db.conn(), bad_uri, &clock),
        Err(AppError::Validation(ValidationError::InvalidFormat { .. }))
    ));

    let mut long_body = draft("Big note", KnowledgeKind::Note);
    long_body.body_md = Some("x".repeat(20_001));
    assert!(matches!(
        knowledge_service::create_knowledge_item(db.conn(), long_body, &clock),
        Err(AppError::Validation(ValidationError::TooLong { .. }))
    ));

    assert_eq!(db.count("knowledge_items"), 0);
}

#[test]
fn missing_local_file_is_preserved_with_a_warning() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let mut input = draft("Local reference", KnowledgeKind::Resource);
    input.local_file_path = Some("/definitely/missing/source.pdf".to_owned());

    let outcome = knowledge_service::create_knowledge_item(db.conn(), input, &clock)
        .expect("create with missing file");
    assert_eq!(outcome.warnings.len(), 1);
    assert_eq!(
        outcome.value.local_file_path.as_deref(),
        Some("/definitely/missing/source.pdf")
    );
    assert_eq!(db.count("knowledge_items"), 1);
}

#[test]
fn relations_are_idempotent_and_symmetric_ones_are_canonical() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let first = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("Alpha", KnowledgeKind::Concept),
        &clock,
    )
    .expect("alpha")
    .value
    .id;
    let second = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("Beta", KnowledgeKind::Concept),
        &clock,
    )
    .expect("beta")
    .value
    .id;

    knowledge_service::add_relation(db.conn(), first, second, "supports", &clock)
        .expect("directed");
    knowledge_service::add_relation(db.conn(), first, second, "supports", &clock)
        .expect("duplicate");
    let detail = knowledge_service::get_knowledge_detail(db.conn(), first).expect("detail");
    assert_eq!(detail.related.len(), 1);
    assert!(!detail.related[0].symmetric);
    assert_eq!(detail.related[0].label, "supports");

    knowledge_service::add_symmetric_relation(db.conn(), second, first, "overlaps", &clock)
        .expect("symmetric");
    knowledge_service::add_symmetric_relation(db.conn(), first, second, "overlaps", &clock)
        .expect("symmetric duplicate");
    let detail = knowledge_service::get_knowledge_detail(db.conn(), first).expect("detail");
    assert_eq!(detail.related.len(), 2);
    assert!(detail.related.iter().any(|row| row.symmetric));

    assert!(matches!(
        knowledge_service::add_relation(db.conn(), first, first, "self", &clock),
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));
    assert!(matches!(
        knowledge_service::add_relation(db.conn(), first, second, "  ", &clock),
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));

    knowledge_service::remove_relation(db.conn(), first, second, "supports").expect("unlink");
    knowledge_service::remove_symmetric_relation(db.conn(), first, second, "overlaps")
        .expect("unlink symmetric");
    assert!(
        knowledge_service::get_knowledge_detail(db.conn(), first)
            .expect("detail")
            .related
            .is_empty()
    );
}

#[test]
fn competency_links_validate_existence_and_survive_archive() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let item = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("Notes", KnowledgeKind::Note),
        &clock,
    )
    .expect("item")
    .value;
    let skill = competency(&db, "Reasoning");
    let missing = new_entity_id();

    assert!(matches!(
        knowledge_service::link_competency(db.conn(), item.id, missing, &clock),
        Err(AppError::NotFound { .. })
    ));
    knowledge_service::link_competency(db.conn(), item.id, skill, &clock).expect("link");
    knowledge_service::link_competency(db.conn(), item.id, skill, &clock).expect("duplicate");
    let detail = knowledge_service::get_knowledge_detail(db.conn(), item.id).expect("detail");
    assert_eq!(detail.competencies.len(), 1);

    competency_service::archive_competency(db.conn(), skill, &clock).expect("archive competency");
    let detail = knowledge_service::get_knowledge_detail(db.conn(), item.id).expect("detail");
    assert_eq!(detail.competencies[0].id, skill);
    assert!(detail.competencies[0].status.is_archived());

    knowledge_service::archive_knowledge_item(db.conn(), item.id, &clock).expect("archive item");
    let detail = knowledge_service::get_knowledge_detail(db.conn(), item.id).expect("detail");
    assert_eq!(detail.competencies.len(), 1);

    knowledge_service::unlink_competency(db.conn(), item.id, skill).expect("unlink");
    assert!(
        knowledge_service::get_knowledge_detail(db.conn(), item.id)
            .expect("detail")
            .competencies
            .is_empty()
    );
}

#[test]
fn competency_sets_replace_atomically_and_ignore_duplicates() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let item = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("Set", KnowledgeKind::Note),
        &clock,
    )
    .expect("item")
    .value;
    let first = competency(&db, "One");
    let second = competency(&db, "Two");
    let missing = new_entity_id();

    knowledge_service::set_competencies(db.conn(), item.id, &[first, first, second], &clock)
        .expect("set");
    assert_eq!(
        knowledge_service::competencies_for(db.conn(), item.id)
            .expect("links")
            .len(),
        2
    );

    assert!(matches!(
        knowledge_service::set_competencies(db.conn(), item.id, &[first, missing], &clock),
        Err(AppError::NotFound { .. })
    ));
    assert_eq!(
        knowledge_service::competencies_for(db.conn(), item.id)
            .expect("unchanged")
            .len(),
        2
    );
}

#[test]
fn missing_knowledge_items_are_reported() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let missing = new_entity_id();

    assert!(matches!(
        knowledge_service::get_knowledge_item(db.conn(), missing),
        Err(AppError::NotFound { .. })
    ));
    assert!(matches!(
        knowledge_service::update_knowledge_item(
            db.conn(),
            missing,
            UpdateKnowledgeItem {
                title: "Ghost".to_owned(),
                kind: KnowledgeKind::Note,
                description: None,
                body_md: None,
                source_uri: None,
                local_file_path: None,
            },
            &clock,
        ),
        Err(AppError::NotFound { .. })
    ));

    let item = knowledge_service::create_knowledge_item(
        db.conn(),
        draft("Real", KnowledgeKind::Note),
        &clock,
    )
    .expect("create")
    .value;
    knowledge_service::archive_knowledge_item(db.conn(), item.id, &clock).expect("archive");
    let archived_edit = knowledge_service::update_knowledge_item(
        db.conn(),
        item.id,
        UpdateKnowledgeItem {
            title: "Changed".to_owned(),
            kind: KnowledgeKind::Note,
            description: None,
            body_md: None,
            source_uri: None,
            local_file_path: None,
        },
        &clock,
    );
    assert!(matches!(
        archived_edit,
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));
    assert_eq!(
        knowledge_service::get_knowledge_item(db.conn(), item.id)
            .expect("get")
            .title,
        "Real"
    );
    let _ = KnowledgeItem::validate_title("unused");
}

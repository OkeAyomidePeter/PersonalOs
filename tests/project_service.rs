mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::{CompetencyStatus, KnowledgeKind};
use personal_os::domain::knowledge::NewKnowledgeItem;
use personal_os::domain::project::{ProjectDraft, ProjectStatus};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{
    competency_service, knowledge_service, progression_service, project_service,
};
use personal_os::storage::repositories::settings_repo;

fn draft(title: &str) -> ProjectDraft {
    ProjectDraft {
        title: title.to_owned(),
        description: None,
        status: ProjectStatus::Active,
        start_date: None,
        target_date: None,
        notes_md: None,
    }
}

#[test]
fn create_update_and_archive_project() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let created = project_service::create_project(db.conn(), draft("Alpha"), &clock)
        .expect("create")
        .value;
    assert_eq!(created.title, "Alpha");
    assert_eq!(created.status, ProjectStatus::Active);

    let updated = project_service::update_project(
        db.conn(),
        created.id,
        ProjectDraft {
            title: "Alpha 2".to_owned(),
            description: Some("desc".to_owned()),
            status: ProjectStatus::Paused,
            start_date: Some("2026-01-01".to_owned()),
            target_date: Some("2026-02-01".to_owned()),
            notes_md: Some("note".to_owned()),
        },
        &clock,
    )
    .expect("update")
    .value;
    assert_eq!(updated.title, "Alpha 2");
    assert_eq!(updated.status, ProjectStatus::Paused);
    assert_eq!(updated.description.as_deref(), Some("desc"));

    let archived =
        project_service::archive_project(db.conn(), created.id, &clock).expect("archive");
    assert!(archived.status.is_archived());
    let err =
        project_service::update_project(db.conn(), created.id, draft("nope"), &clock).unwrap_err();
    assert!(err.to_string().contains("Archived") || format!("{err:?}").contains("Conflict"));
}

#[test]
fn completion_is_idempotent_and_awards_xp_once() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let p = project_service::create_project(db.conn(), draft("P"), &clock)
        .unwrap()
        .value;
    let c1 = project_service::complete_project(db.conn(), p.id, &clock).unwrap();
    let c2 = project_service::complete_project(db.conn(), p.id, &clock).unwrap();
    assert_eq!(c1.completed_at_ms, c2.completed_at_ms);
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 25);
    assert_eq!(db.count("xp_events"), 1);
}

#[test]
fn completion_respects_xp_toggle_and_links_validate() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    settings_repo::load_or_create(db.conn(), NOW_MS).unwrap();
    db.conn()
        .execute("UPDATE app_settings SET xp_enabled = 0 WHERE id = 1", [])
        .unwrap();
    let p = project_service::create_project(db.conn(), draft("P"), &clock)
        .unwrap()
        .value;
    project_service::complete_project(db.conn(), p.id, &clock).unwrap();
    assert_eq!(db.count("xp_events"), 0);

    let comp = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "C".into(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .unwrap();
    let k = knowledge_service::create_knowledge_item(
        db.conn(),
        NewKnowledgeItem {
            title: "K".into(),
            kind: KnowledgeKind::Concept,
            description: None,
            body_md: None,
            source_uri: None,
            local_file_path: None,
        },
        &clock,
    )
    .unwrap()
    .value;
    project_service::link_competency(db.conn(), p.id, comp.id, &clock).unwrap();
    project_service::link_knowledge(db.conn(), p.id, k.id, &clock).unwrap();
    assert_eq!(
        project_service::list_competency_ids(db.conn(), p.id).unwrap(),
        vec![comp.id]
    );
    assert_eq!(
        project_service::list_knowledge_ids(db.conn(), p.id).unwrap(),
        vec![k.id]
    );
}

#[test]
fn invalid_project_is_rejected() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let err = project_service::create_project(db.conn(), draft("   "), &clock).unwrap_err();
    assert!(format!("{err:?}").contains("Required"));
    let err = project_service::create_project(
        db.conn(),
        ProjectDraft {
            start_date: Some("bad".into()),
            ..draft("P")
        },
        &clock,
    )
    .unwrap_err();
    assert!(format!("{err:?}").contains("InvalidFormat"));
}

#[test]
fn completing_via_update_awards_xp_once() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let p = project_service::create_project(db.conn(), draft("P"), &clock)
        .unwrap()
        .value;
    let updated = project_service::update_project(
        db.conn(),
        p.id,
        ProjectDraft {
            status: ProjectStatus::Completed,
            ..draft("P")
        },
        &clock,
    )
    .unwrap()
    .value;
    assert_eq!(updated.status, ProjectStatus::Completed);
    assert!(updated.completed_at_ms.is_some());
    assert_eq!(db.count("xp_events"), 1);
    // explicit completion after update-complete is idempotent
    let again = project_service::complete_project(db.conn(), p.id, &clock).unwrap();
    assert_eq!(again.completed_at_ms, updated.completed_at_ms);
    assert_eq!(db.count("xp_events"), 1);
}

#[test]
fn restore_project_returns_to_active() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let p = project_service::create_project(db.conn(), draft("P"), &clock)
        .unwrap()
        .value;
    let archived = project_service::archive_project(db.conn(), p.id, &clock).unwrap();
    assert!(archived.status.is_archived());
    let restored = project_service::restore_project(db.conn(), p.id, &clock).unwrap();
    assert_eq!(
        restored.status,
        personal_os::domain::project::ProjectStatus::Active
    );
    assert!(restored.archived_at_ms.is_none());
}

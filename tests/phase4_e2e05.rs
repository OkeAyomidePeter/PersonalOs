mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::CompetencyStatus;
use personal_os::domain::enums::KnowledgeKind;
use personal_os::domain::knowledge::NewKnowledgeItem;
use personal_os::domain::project::{ProjectDraft, ProjectStatus};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{
    competency_service, knowledge_service, progression_service, project_service,
};
use personal_os::storage::repositories::settings_repo;

#[test]
fn e2e_05_project_completion_awards_xp_once_and_respects_xp_toggle() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    let competency = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Rust".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("competency");
    let knowledge = knowledge_service::create_knowledge_item(
        db.conn(),
        NewKnowledgeItem {
            title: "Ownership".to_owned(),
            kind: KnowledgeKind::Concept,
            description: None,
            body_md: None,
            source_uri: None,
            local_file_path: None,
        },
        &clock,
    )
    .expect("knowledge")
    .value;

    let project = project_service::create_project(
        db.conn(),
        ProjectDraft {
            title: "Build Personal OS".to_owned(),
            description: Some("ship phase 4".to_owned()),
            status: ProjectStatus::Active,
            start_date: Some("2026-01-01".to_owned()),
            target_date: Some("2026-12-31".to_owned()),
            notes_md: None,
        },
        &clock,
    )
    .expect("project")
    .value;

    project_service::link_competency(db.conn(), project.id, competency.id, &clock)
        .expect("link competency");
    project_service::link_knowledge(db.conn(), project.id, knowledge.id, &clock)
        .expect("link knowledge");

    let completed =
        project_service::complete_project(db.conn(), project.id, &clock).expect("complete");
    assert_eq!(completed.status, ProjectStatus::Completed);
    let completed_at = completed.completed_at_ms.expect("completed_at");
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 25);
    assert_eq!(db.count("xp_events"), 1);

    // Repeat completion action: no duplicate event, no timestamp corruption.
    let completed_again =
        project_service::complete_project(db.conn(), project.id, &clock).expect("complete again");
    assert_eq!(completed_again.completed_at_ms, Some(completed_at));
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 25);
    assert_eq!(db.count("xp_events"), 1);

    // Disable XP and complete another eligible action; verify no new XP event.
    settings_repo::load_or_create(db.conn(), NOW_MS).unwrap();
    db.conn()
        .execute("UPDATE app_settings SET xp_enabled = 0 WHERE id = 1", [])
        .unwrap();
    let project2 = project_service::create_project(
        db.conn(),
        ProjectDraft {
            title: "Second".to_owned(),
            description: None,
            status: ProjectStatus::Active,
            start_date: None,
            target_date: None,
            notes_md: None,
        },
        &clock,
    )
    .expect("project2")
    .value;
    project_service::complete_project(db.conn(), project2.id, &clock).expect("complete2");
    assert_eq!(db.count("xp_events"), 1);
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 25);

    db.reopen();
    let p = project_service::get_project(db.conn(), project.id).expect("reload");
    assert_eq!(p.completed_at_ms, Some(completed_at));
    let comp_ids = project_service::list_competency_ids(db.conn(), project.id).unwrap();
    let know_ids = project_service::list_knowledge_ids(db.conn(), project.id).unwrap();
    assert_eq!(comp_ids, vec![competency.id]);
    assert_eq!(know_ids, vec![knowledge.id]);
}

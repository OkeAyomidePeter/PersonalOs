mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::{CompetencyStatus, KnowledgeKind};
use personal_os::domain::knowledge::NewKnowledgeItem;
use personal_os::domain::objective::{ObjectiveDraft, ObjectiveStatus};
use personal_os::domain::project::{ProjectDraft, ProjectStatus};
use personal_os::domain::review::ReviewDraft;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{
    competency_service, knowledge_service, objective_service, project_service, review_service,
};

#[test]
fn project_objective_review_links_round_trip() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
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

    let p = project_service::create_project(
        db.conn(),
        ProjectDraft {
            title: "P".into(),
            description: None,
            status: ProjectStatus::Active,
            start_date: None,
            target_date: None,
            notes_md: None,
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
    project_service::unlink_competency(db.conn(), p.id, comp.id).unwrap();
    project_service::unlink_knowledge(db.conn(), p.id, k.id).unwrap();
    assert!(
        project_service::list_competency_ids(db.conn(), p.id)
            .unwrap()
            .is_empty()
    );

    let o = objective_service::create_objective(
        db.conn(),
        ObjectiveDraft {
            title: "O".into(),
            description: None,
            status: ObjectiveStatus::Active,
            start_date: None,
            target_date: None,
        },
        &clock,
    )
    .unwrap();
    objective_service::link_competency(db.conn(), o.id, comp.id, &clock).unwrap();
    assert_eq!(
        objective_service::list_competency_ids(db.conn(), o.id).unwrap(),
        vec![comp.id]
    );
    objective_service::unlink_competency(db.conn(), o.id, comp.id).unwrap();
    assert!(
        objective_service::list_competency_ids(db.conn(), o.id)
            .unwrap()
            .is_empty()
    );

    let r = review_service::create_review(
        db.conn(),
        ReviewDraft {
            title: "R".into(),
            review_type: "weekly".into(),
            review_date: "2026-01-01".into(),
            body_md: "".into(),
        },
        &clock,
    )
    .unwrap();
    review_service::link_competency(db.conn(), r.id, comp.id, &clock).unwrap();
    assert_eq!(
        review_service::list_competency_ids(db.conn(), r.id).unwrap(),
        vec![comp.id]
    );
    review_service::unlink_competency(db.conn(), r.id, comp.id).unwrap();
    assert!(
        review_service::list_competency_ids(db.conn(), r.id)
            .unwrap()
            .is_empty()
    );
}

mod common;
use common::{NOW_MS, TestDb};
use personal_os::domain::objective::{ObjectiveDraft, ObjectiveStatus};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::objective_service;

fn draft(title: &str) -> ObjectiveDraft {
    ObjectiveDraft {
        title: title.to_owned(),
        description: None,
        status: ObjectiveStatus::Active,
        start_date: None,
        target_date: None,
    }
}

#[test]
fn create_update_archive_objective() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let o = objective_service::create_objective(db.conn(), draft("O1"), &clock).unwrap();
    assert_eq!(o.title, "O1");
    let o2 = objective_service::update_objective(
        db.conn(),
        o.id,
        ObjectiveDraft {
            title: "O2".into(),
            description: Some("d".into()),
            status: ObjectiveStatus::Paused,
            start_date: Some("2026-01-01".into()),
            target_date: Some("2026-12-31".into()),
        },
        &clock,
    )
    .unwrap();
    assert_eq!(o2.status, ObjectiveStatus::Paused);
    let archived = objective_service::archive_objective(db.conn(), o.id, &clock).unwrap();
    assert!(archived.status.is_archived());
    assert!(objective_service::update_objective(db.conn(), o.id, draft("x"), &clock).is_err());
}

#[test]
fn invalid_objective_rejected() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    assert!(objective_service::create_objective(db.conn(), draft(" "), &clock).is_err());
}

#[test]
fn complete_and_restore_objective() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let o = objective_service::create_objective(db.conn(), draft("O1"), &clock).unwrap();
    let completed = objective_service::complete_objective(db.conn(), o.id, &clock).unwrap();
    assert_eq!(completed.status, ObjectiveStatus::Completed);
    assert!(completed.completed_at_ms.is_some());
    let completed_again = objective_service::complete_objective(db.conn(), o.id, &clock).unwrap();
    assert_eq!(completed_again.completed_at_ms, completed.completed_at_ms);

    let archived = objective_service::archive_objective(db.conn(), o.id, &clock).unwrap();
    assert!(archived.status.is_archived());
    let restored = objective_service::restore_objective(db.conn(), o.id, &clock).unwrap();
    assert_eq!(restored.status, ObjectiveStatus::Active);
    assert!(restored.archived_at_ms.is_none());
}

mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::assessment::{AssessmentDraft, AssessmentKind};
use personal_os::domain::competency::{DisplayedCompetencyLevel, NewCompetency};
use personal_os::domain::enums::CompetencyStatus;
use personal_os::domain::ids::EntityId;
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{assessment_service, competency_service};

fn competency(db: &TestDb, name: &str, status: CompetencyStatus) -> EntityId {
    let created = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: name.to_owned(),
            description: None,
            status: if status.is_archived() {
                CompetencyStatus::Active
            } else {
                status
            },
        },
        &FixedClock::from_millis(NOW_MS),
    )
    .expect("create competency");
    if status.is_archived() {
        competency_service::archive_competency(
            db.conn(),
            created.id,
            &FixedClock::from_millis(NOW_MS),
        )
        .expect("archive competency");
    }
    created.id
}

fn draft(competency_id: EntityId, kind: AssessmentKind, level: u8) -> AssessmentDraft {
    AssessmentDraft {
        competency_id,
        kind,
        assessment_type: "Observed practice".to_owned(),
        assessed_at_ms: NOW_MS,
        level_awarded: level,
        confidence: Some(3),
        summary: Some("summary".to_owned()),
        rubric_snapshot_json: String::new(),
        confirm_archived_competency: false,
    }
}

#[test]
fn estimate_does_not_set_current_demonstrated_level() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let id = competency(&db, "Writing", CompetencyStatus::Active);

    assessment_service::record_estimate(db.conn(), draft(id, AssessmentKind::Estimate, 4), &clock)
        .expect("record estimate");

    let level = assessment_service::get_current_level(db.conn(), id).expect("level");
    assert_eq!(level, DisplayedCompetencyLevel::Unassessed);
    let assessments = assessment_service::list_assessments(db.conn(), id, true).expect("list");
    assert_eq!(assessments.len(), 1);
    assert_eq!(assessments[0].kind, AssessmentKind::Estimate);
}

#[test]
fn demonstrated_assessment_sets_level_and_voided_latest_falls_back() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let id = competency(&db, "Reasoning", CompetencyStatus::Active);

    assessment_service::record_demonstrated_assessment(
        db.conn(),
        draft(id, AssessmentKind::Demonstrated, 2),
        &clock,
    )
    .expect("record level 2");
    clock.advance_millis(1_000);
    let latest = assessment_service::record_demonstrated_assessment(
        db.conn(),
        AssessmentDraft {
            assessed_at_ms: NOW_MS + 10_000,
            level_awarded: 4,
            ..draft(id, AssessmentKind::Demonstrated, 4)
        },
        &clock,
    )
    .expect("record level 4");

    let level = assessment_service::get_current_level(db.conn(), id).expect("level");
    assert!(matches!(
        level,
        DisplayedCompetencyLevel::Demonstrated { .. }
    ));

    assessment_service::void_assessment(db.conn(), latest.id, "entered in error", &clock)
        .expect("void");
    let level = assessment_service::get_current_level(db.conn(), id).expect("level after void");
    match level {
        DisplayedCompetencyLevel::Demonstrated { level, .. } => assert_eq!(level.get(), 2),
        other => panic!("expected demonstrated level, got {other:?}"),
    }
}

#[test]
fn invalid_assessments_are_rejected_and_archived_requires_confirmation() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let active = competency(&db, "Active", CompetencyStatus::Active);
    let archived = competency(&db, "Archived", CompetencyStatus::Archived);

    let mut bad = draft(active, AssessmentKind::Demonstrated, 0);
    bad.level_awarded = 0;
    assert!(matches!(
        assessment_service::record_demonstrated_assessment(db.conn(), bad, &clock),
        Err(AppError::Validation(ValidationError::OutOfRange { .. }))
    ));

    let mut bad_conf = draft(active, AssessmentKind::Demonstrated, 2);
    bad_conf.confidence = Some(9);
    assert!(matches!(
        assessment_service::record_demonstrated_assessment(db.conn(), bad_conf, &clock),
        Err(AppError::Validation(ValidationError::OutOfRange { .. }))
    ));

    let mut blank = draft(active, AssessmentKind::Demonstrated, 2);
    blank.assessment_type = "   ".to_owned();
    assert!(matches!(
        assessment_service::record_demonstrated_assessment(db.conn(), blank, &clock),
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));

    let err = assessment_service::record_demonstrated_assessment(
        db.conn(),
        draft(archived, AssessmentKind::Demonstrated, 2),
        &clock,
    );
    assert!(matches!(
        err,
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));

    let mut confirmed = draft(archived, AssessmentKind::Demonstrated, 2);
    confirmed.confirm_archived_competency = true;
    assert!(
        assessment_service::record_demonstrated_assessment(db.conn(), confirmed, &clock).is_ok()
    );
    assert_eq!(db.count("assessments"), 1);
}

#[test]
fn void_requires_reason_and_is_not_reapplied() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let id = competency(&db, "Test", CompetencyStatus::Active);
    let assessment = assessment_service::record_demonstrated_assessment(
        db.conn(),
        draft(id, AssessmentKind::Demonstrated, 3),
        &clock,
    )
    .expect("record");

    assert!(matches!(
        assessment_service::void_assessment(db.conn(), assessment.id, "  ", &clock),
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));
    assessment_service::void_assessment(db.conn(), assessment.id, "mistake", &clock).expect("void");
    assert!(matches!(
        assessment_service::void_assessment(db.conn(), assessment.id, "again", &clock),
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));
}

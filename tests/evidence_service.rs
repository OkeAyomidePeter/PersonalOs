mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::assessment::{AssessmentDraft, AssessmentKind};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::CompetencyStatus;
use personal_os::domain::evidence::{EvidenceType, NewEvidence, UpdateEvidence};
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{assessment_service, competency_service, evidence_service};

#[test]
fn evidence_can_be_created_updated_linked_and_preserves_missing_file() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let competency = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Writing".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("competency");
    let assessment = assessment_service::record_demonstrated_assessment(
        db.conn(),
        AssessmentDraft {
            competency_id: competency.id,
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Recorded explanation".to_owned(),
            assessed_at_ms: NOW_MS,
            level_awarded: 3,
            confidence: None,
            summary: None,
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("assessment");

    let outcome = evidence_service::create_evidence(
        db.conn(),
        NewEvidence {
            title: "Demo recording".to_owned(),
            evidence_type: EvidenceType::File,
            description: None,
            text_content: None,
            external_uri: None,
            local_file_path: Some("/missing/demo.mp4".to_owned()),
            captured_at_ms: Some(NOW_MS),
        },
        &clock,
    )
    .expect("create evidence");
    assert_eq!(outcome.warnings.len(), 1);
    assert_eq!(
        outcome.value.local_file_path.as_deref(),
        Some("/missing/demo.mp4")
    );

    assessment_service::link_evidence(db.conn(), assessment.id, outcome.value.id).expect("link");
    let linked = personal_os::storage::repositories::evidence_repo::list_for_assessment(
        db.conn(),
        assessment.id,
    )
    .expect("list");
    assert_eq!(linked.len(), 1);

    clock.advance_millis(1000);
    let updated = evidence_service::update_evidence(
        db.conn(),
        outcome.value.id,
        UpdateEvidence {
            title: "Demo recording updated".to_owned(),
            evidence_type: EvidenceType::Link,
            description: Some("notes".to_owned()),
            text_content: None,
            external_uri: Some("https://example.com/demo".to_owned()),
            local_file_path: None,
            captured_at_ms: Some(NOW_MS),
        },
        &clock,
    )
    .expect("update")
    .value;
    assert_eq!(updated.title, "Demo recording updated");
    assert_eq!(
        updated.external_uri.as_deref(),
        Some("https://example.com/demo")
    );

    assert!(matches!(
        evidence_service::delete_evidence(db.conn(), outcome.value.id),
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));

    assessment_service::unlink_evidence(db.conn(), assessment.id, outcome.value.id)
        .expect("unlink");
    evidence_service::delete_evidence(db.conn(), outcome.value.id).expect("delete");
    assert_eq!(db.count("evidence"), 0);
}

#[test]
fn evidence_validation_rejects_bad_inputs() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    assert!(matches!(
        evidence_service::create_evidence(
            db.conn(),
            NewEvidence {
                title: "   ".to_owned(),
                evidence_type: EvidenceType::Text,
                description: None,
                text_content: Some("x".to_owned()),
                external_uri: None,
                local_file_path: None,
                captured_at_ms: None,
            },
            &clock,
        ),
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));
    assert!(matches!(
        evidence_service::create_evidence(
            db.conn(),
            NewEvidence {
                title: "Bad".to_owned(),
                evidence_type: EvidenceType::Link,
                description: None,
                text_content: None,
                external_uri: Some("javascript:alert(1)".to_owned()),
                local_file_path: None,
                captured_at_ms: None,
            },
            &clock,
        ),
        Err(AppError::Validation(ValidationError::InvalidFormat { .. }))
    ));
}

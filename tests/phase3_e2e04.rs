mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::assessment::{AssessmentDraft, AssessmentKind};
use personal_os::domain::competency::{DisplayedCompetencyLevel, NewCompetency};
use personal_os::domain::enums::CompetencyStatus;
use personal_os::domain::evidence::{EvidenceType, NewEvidence};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{
    assessment_service, competency_service, evidence_service, progression_service,
};

#[test]
fn e2e_04_assessment_evidence_progression_and_xp_independence() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    // User-authored rubric (stored as versioned JSON).
    let competency = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Recorded explanation".to_owned(),
            description: Some("Explain ideas clearly".to_owned()),
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("create competency");
    let rubric = r#"{"version":1,"criteria":[{"level":1,"label":"Foundational","text":"Can explain with support"}]}"#;
    competency_service::update_competency_rubric(db.conn(), competency.id, rubric, &clock)
        .expect("save rubric");

    // Initial estimate does not set demonstrated level.
    assessment_service::record_estimate(
        db.conn(),
        AssessmentDraft {
            competency_id: competency.id,
            kind: AssessmentKind::Estimate,
            assessment_type: "Self-estimate".to_owned(),
            assessed_at_ms: NOW_MS,
            level_awarded: 2,
            confidence: Some(2),
            summary: Some("Starting point".to_owned()),
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("record estimate");
    assert_eq!(
        assessment_service::get_current_level(db.conn(), competency.id).unwrap(),
        DisplayedCompetencyLevel::Unassessed
    );

    // Evidence.
    let evidence = evidence_service::create_evidence(
        db.conn(),
        NewEvidence {
            title: "Demo video".to_owned(),
            evidence_type: EvidenceType::File,
            description: None,
            text_content: None,
            external_uri: None,
            local_file_path: Some("/missing/demo.mp4".to_owned()),
            captured_at_ms: Some(NOW_MS),
        },
        &clock,
    )
    .expect("create evidence")
    .value;

    // Demonstrated assessment with evidence.
    clock.advance_millis(1000);
    let demonstrated = assessment_service::record_demonstrated_assessment(
        db.conn(),
        AssessmentDraft {
            competency_id: competency.id,
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Recorded explanation".to_owned(),
            assessed_at_ms: NOW_MS + 1000,
            level_awarded: 3,
            confidence: Some(4),
            summary: Some("Clear explanation".to_owned()),
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("record demonstrated");
    assessment_service::link_evidence(db.conn(), demonstrated.id, evidence.id)
        .expect("link evidence");

    let level = assessment_service::get_current_level(db.conn(), competency.id).unwrap();
    match level {
        DisplayedCompetencyLevel::Demonstrated { level, .. } => assert_eq!(level.get(), 3),
        other => panic!("expected demonstrated, got {other:?}"),
    }
    // XP awarded once for demonstrated assessment.
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 15);

    // Void assessment with reason; level reverts to Unassessed (no prior demonstrated).
    assessment_service::void_assessment(db.conn(), demonstrated.id, "entered in error", &clock)
        .expect("void");
    assert_eq!(
        assessment_service::get_current_level(db.conn(), competency.id).unwrap(),
        DisplayedCompetencyLevel::Unassessed
    );
    // XP is independent: voiding assessment does not auto-void XP history.
    assert_eq!(progression_service::get_balance(db.conn()).unwrap(), 15);

    // Evidence and assessments persist across restart.
    db.reopen();
    let assessments = assessment_service::list_assessments(db.conn(), competency.id, true).unwrap();
    assert_eq!(assessments.len(), 2);
    assert!(assessments.iter().any(|a| a.is_voided));
    let linked =
        assessment_service::list_evidence_for_assessment(db.conn(), demonstrated.id).unwrap();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].title, "Demo video");
}

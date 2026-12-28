mod common;

use common::{NOW_MS, TestDb};
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::{CompetencyStatus, TechniqueStatus, TechniqueTrialOutcome};
use personal_os::domain::ids::{EntityId, new_entity_id};
use personal_os::domain::technique::{
    NewTechnique, NewTechniqueTrial, TechniqueFilter, TechniqueSort, UpdateTechnique,
};
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::competency_service;
use personal_os::services::technique_service;

fn draft(name: &str) -> NewTechnique {
    NewTechnique {
        name: name.to_owned(),
        description: None,
        procedure_md: None,
        source_label: None,
        source_uri: None,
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

fn trial_draft(at_ms: i64, outcome: TechniqueTrialOutcome) -> NewTechniqueTrial {
    NewTechniqueTrial {
        trial_at_ms: at_ms,
        context: None,
        outcome,
        notes: None,
        allow_future: false,
        submission_id: None,
    }
}

#[test]
fn create_edit_and_list_persists_user_written_details() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    let mut input = draft("  Review loop  ");
    input.description = Some("  A user-written practice  ".to_owned());
    input.procedure_md = Some("1. Write\n2. Review".to_owned());
    input.source_label = Some("Personal notes".to_owned());
    let created = technique_service::create_technique(db.conn(), input, &clock).expect("create");
    assert_eq!(created.name, "Review loop");
    assert_eq!(created.status, TechniqueStatus::Proposed);
    assert_eq!(created.created_at_ms, NOW_MS);

    clock.advance_millis(1_000);
    let updated = technique_service::update_technique(
        db.conn(),
        created.id,
        UpdateTechnique {
            name: "Review loop".to_owned(),
            description: None,
            procedure_md: Some("Updated steps".to_owned()),
            source_label: None,
            source_uri: None,
        },
        &clock,
    )
    .expect("update");
    assert_eq!(updated.procedure_md.as_deref(), Some("Updated steps"));
    assert_eq!(updated.created_at_ms, NOW_MS);
    assert_eq!(updated.updated_at_ms, NOW_MS + 1_000);

    let listed = technique_service::list_techniques(
        db.conn(),
        &TechniqueFilter::default(),
        TechniqueSort::Name,
    )
    .expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Review loop");

    db.reopen();
    let detail = technique_service::get_technique_detail(db.conn(), created.id).expect("detail");
    assert_eq!(
        detail.technique.procedure_md.as_deref(),
        Some("Updated steps")
    );
}

#[test]
fn invalid_drafts_and_missing_identifiers_are_rejected() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);

    assert!(matches!(
        technique_service::create_technique(db.conn(), draft("  "), &clock),
        Err(AppError::Validation(ValidationError::Required { .. }))
    ));
    let missing = new_entity_id();
    assert!(matches!(
        technique_service::set_status(db.conn(), missing, TechniqueStatus::Testing, &clock),
        Err(AppError::NotFound { .. })
    ));
    assert!(matches!(
        technique_service::record_trial(
            db.conn(),
            missing,
            trial_draft(NOW_MS, TechniqueTrialOutcome::Worked),
            &clock,
        ),
        Err(AppError::NotFound { .. })
    ));
    assert_eq!(db.count("techniques"), 0);
    assert_eq!(db.count("technique_trials"), 0);
}

#[test]
fn lifecycle_enforces_transitions_and_warns_on_untrialled_adoption() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let technique = technique_service::create_technique(db.conn(), draft("Trial me"), &clock)
        .expect("create")
        .id;

    let adopted =
        technique_service::set_status(db.conn(), technique, TechniqueStatus::Adopted, &clock)
            .expect("adopt before trial");
    assert_eq!(adopted.value.status, TechniqueStatus::Adopted);
    assert_eq!(adopted.warnings.len(), 1);
    assert!(adopted.warnings[0].contains("trial"));

    assert!(matches!(
        technique_service::set_status(db.conn(), technique, TechniqueStatus::Testing, &clock),
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));

    technique_service::set_status(db.conn(), technique, TechniqueStatus::Retired, &clock)
        .expect("retire");
    let reopened =
        technique_service::set_status(db.conn(), technique, TechniqueStatus::Proposed, &clock)
            .expect("reopen");
    assert_eq!(reopened.value.status, TechniqueStatus::Proposed);
    assert!(reopened.warnings.is_empty());
}

#[test]
fn competency_links_deduplicate_and_roll_back_on_unknown_ids() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let technique = technique_service::create_technique(db.conn(), draft("Linked"), &clock)
        .expect("create")
        .id;
    let first = competency(&db, "Writing");
    let second = competency(&db, "Reading");
    let missing = new_entity_id();

    technique_service::set_competencies(db.conn(), technique, &[first, first, second], &clock)
        .expect("set links");
    let detail = technique_service::get_technique_detail(db.conn(), technique).expect("detail");
    assert_eq!(detail.competencies.len(), 2);

    assert!(matches!(
        technique_service::set_competencies(db.conn(), technique, &[first, missing], &clock),
        Err(AppError::NotFound { .. })
    ));
    let detail = technique_service::get_technique_detail(db.conn(), technique).expect("detail");
    assert_eq!(detail.competencies.len(), 2);

    technique_service::set_competencies(db.conn(), technique, &[], &clock).expect("clear");
    assert!(
        technique_service::get_technique_detail(db.conn(), technique)
            .expect("detail")
            .competencies
            .is_empty()
    );
}

#[test]
fn trials_are_append_only_with_backdating_future_confirmation_and_deduplication() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(NOW_MS);
    let technique = technique_service::create_technique(db.conn(), draft("Trials"), &clock)
        .expect("create")
        .id;

    technique_service::record_trial(
        db.conn(),
        technique,
        trial_draft(NOW_MS - 86_400_000, TechniqueTrialOutcome::Mixed),
        &clock,
    )
    .expect("backdated");

    let future = trial_draft(NOW_MS + 86_400_000, TechniqueTrialOutcome::Worked);
    assert!(matches!(
        technique_service::record_trial(db.conn(), technique, future, &clock),
        Err(AppError::Validation(ValidationError::Conflict { .. }))
    ));
    let mut confirmed = trial_draft(NOW_MS + 86_400_000, TechniqueTrialOutcome::Worked);
    confirmed.allow_future = true;
    let future_outcome = technique_service::record_trial(db.conn(), technique, confirmed, &clock)
        .expect("confirmed future");
    assert_eq!(future_outcome.warnings.len(), 1);

    let submission = new_entity_id();
    let mut first = trial_draft(NOW_MS, TechniqueTrialOutcome::Worked);
    first.submission_id = Some(submission);
    technique_service::record_trial(db.conn(), technique, first.clone(), &clock).expect("first");
    technique_service::record_trial(db.conn(), technique, first, &clock).expect("double click");

    let trials = technique_service::list_trials(db.conn(), technique).expect("trials");
    assert_eq!(trials.len(), 3);
    assert_eq!(trials[0].trial_at_ms, NOW_MS + 86_400_000);

    let listed = technique_service::list_techniques(
        db.conn(),
        &TechniqueFilter::default(),
        TechniqueSort::LastTrial,
    )
    .expect("list");
    assert_eq!(listed[0].trial_count, 3);
    assert_eq!(listed[0].last_trial_at_ms, Some(NOW_MS + 86_400_000));

    assert!(matches!(
        technique_service::record_trial(
            db.conn(),
            technique,
            trial_draft(0, TechniqueTrialOutcome::Worked),
            &clock,
        ),
        Err(AppError::Validation(ValidationError::OutOfRange { .. }))
    ));
}

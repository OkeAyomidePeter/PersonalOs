mod common;

use common::TestDb;
use personal_os::domain::engagement::{
    EngagementFactor, EngagementStatus, FactorFeedback, SessionFactorDraft, StartSessionDraft,
};
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{engagement_service, progression_service};

#[test]
fn e2e_06_incup_session_enforces_single_active_awards_xp_once_and_records_feedback() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let session = engagement_service::start_session(
        db.conn(),
        StartSessionDraft {
            task_label: "Study CPU pipelining".to_owned(),
            objective_id: None,
            competency_id: None,
            planned_duration_minutes: Some(30),
            factors: vec![
                SessionFactorDraft {
                    factor: EngagementFactor::Interest,
                    intervention: Some("Trace an instruction through stages".to_owned()),
                },
                SessionFactorDraft {
                    factor: EngagementFactor::Challenge,
                    intervention: None,
                },
            ],
        },
        &clock,
    )
    .expect("start session");
    assert_eq!(session.status, EngagementStatus::Active);
    assert_eq!(session.factors.len(), 2);

    // Second active session is rejected
    let conflict = engagement_service::start_session(
        db.conn(),
        StartSessionDraft {
            task_label: "Another task".to_owned(),
            objective_id: None,
            competency_id: None,
            planned_duration_minutes: None,
            factors: vec![],
        },
        &clock,
    )
    .expect_err("single active session enforced");
    assert!(matches!(
        conflict,
        AppError::Validation(ValidationError::Conflict { .. })
    ));

    // Advance clock 25 minutes and complete
    clock.advance_millis(25 * 60 * 1000);
    let outcome = engagement_service::finish_session(
        db.conn(),
        session.id,
        EngagementStatus::Completed,
        Some("Finished pipeline hazards"),
        &[
            FactorFeedback {
                factor: EngagementFactor::Interest,
                helpfulness: Some(5),
            },
            FactorFeedback {
                factor: EngagementFactor::Challenge,
                helpfulness: Some(4),
            },
        ],
        &clock,
    )
    .expect("finish session");
    assert!(outcome.warnings.is_empty());
    assert_eq!(outcome.value.status, EngagementStatus::Completed);
    assert_eq!(outcome.value.actual_duration_seconds, Some(25 * 60));
    assert_eq!(progression_service::get_balance(db.conn()).expect("xp"), 10);

    // Repeat finish rejected, no duplicate XP
    let repeat = engagement_service::finish_session(
        db.conn(),
        session.id,
        EngagementStatus::Completed,
        None,
        &[],
        &clock,
    )
    .expect_err("repeat finish rejected");
    assert!(matches!(
        repeat,
        AppError::Validation(ValidationError::Conflict { .. })
    ));
    assert_eq!(progression_service::get_balance(db.conn()).expect("xp"), 10);
}

#[test]
fn e2e_07_active_session_persists_across_restart_and_interrupt_awards_no_xp() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let session = engagement_service::start_session(
        db.conn(),
        StartSessionDraft {
            task_label: "Deep reading".to_owned(),
            objective_id: None,
            competency_id: None,
            planned_duration_minutes: Some(45),
            factors: vec![],
        },
        &clock,
    )
    .expect("start session");

    // Simulate app close & reopen
    db.reopen();
    let active = engagement_service::get_active_session(db.conn())
        .expect("query active")
        .expect("active session preserved across restart");
    assert_eq!(active.id, session.id);
    assert_eq!(active.task_label, "Deep reading");

    clock.advance_millis(10 * 60 * 1000);
    let interrupted = engagement_service::interrupt_session(
        db.conn(),
        active.id,
        Some("Interrupted by call"),
        &clock,
    )
    .expect("interrupt");
    assert_eq!(interrupted.value.status, EngagementStatus::Interrupted);
    assert_eq!(interrupted.value.actual_duration_seconds, Some(10 * 60));
    assert_eq!(
        progression_service::get_balance(db.conn()).expect("no xp"),
        0
    );
    assert!(
        engagement_service::get_active_session(db.conn())
            .expect("query")
            .is_none()
    );
}

#[test]
fn factor_statistics_require_minimum_samples_and_backwards_clock_clamps() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    // 2 rated sessions for Interest (< 3), 0 for others
    for i in 0..2 {
        let s = engagement_service::start_session(
            db.conn(),
            StartSessionDraft {
                task_label: format!("Session {i}"),
                objective_id: None,
                competency_id: None,
                planned_duration_minutes: None,
                factors: vec![SessionFactorDraft {
                    factor: EngagementFactor::Interest,
                    intervention: None,
                }],
            },
            &clock,
        )
        .expect("start");
        clock.advance_millis(60_000);
        engagement_service::finish_session(
            db.conn(),
            s.id,
            EngagementStatus::Partial,
            None,
            &[FactorFeedback {
                factor: EngagementFactor::Interest,
                helpfulness: Some(4),
            }],
            &clock,
        )
        .expect("finish partial");
    }
    // Partial sessions award no XP
    assert_eq!(
        progression_service::get_balance(db.conn()).expect("no xp"),
        0
    );

    let stats_below = engagement_service::factor_statistics(db.conn(), 3).expect("stats");
    let interest = stats_below
        .iter()
        .find(|s| s.factor == EngagementFactor::Interest)
        .expect("interest");
    assert_eq!(interest.selected_count, 2);
    assert_eq!(interest.rated_count, 2);
    assert_eq!(interest.average_helpfulness, None);

    // 3rd rated session with backwards clock
    let s3 = engagement_service::start_session(
        db.conn(),
        StartSessionDraft {
            task_label: "Session 3".to_owned(),
            objective_id: None,
            competency_id: None,
            planned_duration_minutes: None,
            factors: vec![SessionFactorDraft {
                factor: EngagementFactor::Interest,
                intervention: None,
            }],
        },
        &clock,
    )
    .expect("start 3");
    clock.set_millis(common::NOW_MS - 5_000);
    let out3 = engagement_service::finish_session(
        db.conn(),
        s3.id,
        EngagementStatus::Completed,
        None,
        &[FactorFeedback {
            factor: EngagementFactor::Interest,
            helpfulness: Some(5),
        }],
        &clock,
    )
    .expect("finish 3");
    assert_eq!(out3.value.actual_duration_seconds, Some(0));
    assert_eq!(out3.warnings.len(), 1);

    let stats_met = engagement_service::factor_statistics(db.conn(), 3).expect("stats");
    let interest_met = stats_met
        .iter()
        .find(|s| s.factor == EngagementFactor::Interest)
        .expect("interest");
    assert_eq!(interest_met.rated_count, 3);
    assert!(interest_met.average_helpfulness.is_some());
}

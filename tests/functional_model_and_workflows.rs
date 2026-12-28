mod common;

use common::TestDb;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::domain::assessment::{AssessmentDraft, AssessmentKind};
use personal_os::domain::attribute::NewAttribute;
use personal_os::domain::competency::{
    CompetencyFilter, CompetencySort, DisplayedCompetencyLevel, NewCompetency, RubricCriterion,
    RubricDefinition, SUPPORTED_RUBRIC_VERSION,
};
use personal_os::domain::enums::{CompetencyStatus, KnowledgeKind};
use personal_os::domain::evidence::EvidenceType;
use personal_os::domain::ids::new_entity_id;
use personal_os::domain::knowledge::NewKnowledgeItem;
use personal_os::domain::settings::default_settings;
use personal_os::domain::technique::NewTechnique;
use personal_os::errors::{AppError, ValidationError};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{
    ServiceContext, assessment_service, attribute_service, competency_service, evidence_service,
    knowledge_service, technique_service,
};
use personal_os::ui::capabilities::CapabilityTab;
use personal_os::ui::development::DevelopmentTab;
use personal_os::ui::layout::render_app_shell;
use personal_os::ui::navigation::Page;

struct UiFixture {
    state: AppState,
    db: TestDb,
}

fn harness_with(db: TestDb) -> Harness<'static, UiFixture> {
    let mut state = AppState::new(default_settings(0), Vec::new());
    state.onboarding.open = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 820.0))
        .build_ui_state(
            |ui, fixture: &mut UiFixture| {
                let mut services = ServiceContext::new(fixture.db.conn_mut());
                render_app_shell(ui, &mut fixture.state, &mut services);
            },
            UiFixture { state, db },
        );
    harness.run();
    harness
}

#[test]
fn competency_list_and_attribute_detail_reflect_demonstrated_estimates_and_voids() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let attr = attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: "Communication".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("attr");
    let comp = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Technical Writing".to_owned(),
            description: Some("Clear engineering specs".to_owned()),
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("comp");
    competency_service::link_attribute(db.conn(), comp.id, attr.id, &clock).expect("link");

    // 1. Estimate only -> list stays Unassessed, attribute activity shows estimates only
    assessment_service::record_estimate(
        db.conn(),
        AssessmentDraft {
            competency_id: comp.id,
            kind: AssessmentKind::Estimate,
            assessment_type: "Self check".to_owned(),
            assessed_at_ms: common::NOW_MS,
            level_awarded: 4,
            confidence: Some(3),
            summary: None,
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("estimate");

    let list_est = competency_service::list_competencies(
        db.conn(),
        CompetencyFilter::default(),
        CompetencySort::Name,
    )
    .expect("list");
    assert_eq!(
        list_est[0].displayed_level,
        DisplayedCompetencyLevel::Unassessed
    );

    let mut harness = harness_with(db);
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness.get_by_label("Communication");
    // Attribute detail shows 1 initial estimate, 0 demonstrated
    assert!(
        harness
            .query_by_label_contains("1 initial estimate(s) recorded")
            .is_some()
    );

    // 2. Record demonstrated level 3 -> Competency list & Attribute detail both show Level 3 · Proficient
    let demo = assessment_service::record_demonstrated_assessment(
        harness.state().db.conn(),
        AssessmentDraft {
            competency_id: comp.id,
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Spec review".to_owned(),
            assessed_at_ms: common::NOW_MS + 1000,
            level_awarded: 3,
            confidence: Some(4),
            summary: Some("Solid architecture doc".to_owned()),
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("demonstrated");
    harness.run();
    assert!(
        harness
            .query_by_label_contains("1 demonstrated assessment(s)")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("Level 3 · Proficient")
            .is_some()
    );

    harness.get_by_label("Competencies").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Technical Writing · Level 3 · Proficient")
            .is_some()
    );

    // 3. Void demonstrated assessment -> reverts to Unassessed in list
    assessment_service::void_assessment(
        harness.state().db.conn(),
        demo.id,
        "Recorded on wrong competency",
        &clock,
    )
    .expect("void");
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Technical Writing · Unassessed")
            .is_some()
    );
}

#[test]
fn structured_rubric_editor_validation_and_historical_snapshot_preservation() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let comp = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "System Design".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("comp");

    // Validate domain rubric rules directly (blank name, duplicate ID, zero weight)
    let dup_id = new_entity_id();
    assert!(matches!(
        RubricDefinition {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: vec![
                RubricCriterion {
                    id: dup_id,
                    name: "A".to_owned(),
                    description: None,
                    weight: None,
                },
                RubricCriterion {
                    id: dup_id,
                    name: "B".to_owned(),
                    description: None,
                    weight: None,
                },
            ],
        }
        .validate(),
        Err(ValidationError::Conflict { .. })
    ));
    assert!(matches!(
        RubricDefinition {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: vec![RubricCriterion {
                id: new_entity_id(),
                name: "   ".to_owned(),
                description: None,
                weight: None,
            }],
        }
        .validate(),
        Err(ValidationError::Required { .. })
    ));
    assert!(matches!(
        RubricDefinition {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: vec![RubricCriterion {
                id: new_entity_id(),
                name: "Clarity".to_owned(),
                description: None,
                weight: Some(0),
            }],
        }
        .validate(),
        Err(ValidationError::OutOfRange { .. })
    ));
    assert!(matches!(
        competency_service::update_competency_rubric(
            db.conn(),
            comp.id,
            r#"{"version":2,"criteria":[]}"#,
            &clock
        ),
        Err(AppError::Validation(ValidationError::InvalidFormat { .. }))
    ));

    let mut harness = harness_with(db);
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness.get_by_label("Competencies").click();
    harness.run();
    harness.get_by_label("System Design · Unassessed").click();
    harness.run();
    harness.get_by_label("Open assessment tools").click();
    harness.run();

    // Empty criterion name rejected in structured UI
    harness.get_by_label("Add criterion").click();
    harness.run();
    harness.get_by_label("Criterion name is required.");

    // Add structured criterion without typing JSON
    harness.get_by_label("New criterion name").focus();
    harness.run();
    harness
        .get_by_label("New criterion name")
        .type_text("Trade-off analysis");
    harness.run();
    harness.get_by_label("New criterion guidance").focus();
    harness.run();
    harness
        .get_by_label("New criterion guidance")
        .type_text("Explains latency vs consistency");
    harness.run();
    harness.get_by_label("Add criterion").click();
    harness.run();
    harness.get_by_label("Save rubric").click();
    harness.run();
    harness.get_by_label_contains("Rubric saved.");

    // Record assessment -> snapshots "Trade-off analysis"
    let recorded = assessment_service::record_demonstrated_assessment(
        harness.state().db.conn(),
        AssessmentDraft {
            competency_id: comp.id,
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Architecture review".to_owned(),
            assessed_at_ms: common::NOW_MS,
            level_awarded: 3,
            confidence: None,
            summary: None,
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: false,
        },
        &clock,
    )
    .expect("record");

    // Edit current rubric to a new criterion
    competency_service::update_competency_rubric_definition(
        harness.state().db.conn(),
        comp.id,
        &RubricDefinition {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: vec![RubricCriterion {
                id: new_entity_id(),
                name: "Failure mode coverage".to_owned(),
                description: None,
                weight: None,
            }],
        },
        &clock,
    )
    .expect("update rubric");

    // Historical assessment snapshot still contains "Trade-off analysis"
    let stored = assessment_service::list_assessments(harness.state().db.conn(), comp.id, true)
        .expect("list");
    assert_eq!(stored.len(), 1);
    let snap = RubricDefinition::parse_json(&stored[0].rubric_snapshot_json).expect("snap");
    assert_eq!(snap.criteria[0].name, "Trade-off analysis");
    let _ = recorded;

    // UI History tab renders the historical snapshot
    harness.get_by_label("Refresh assessments").click();
    harness.run();
    harness.get_by_label("History").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Trade-off analysis")
            .is_some()
    );
}

#[test]
fn assessment_date_confidence_validation_and_evidence_lifecycle_work() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);
    let comp = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Debugging".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("comp");

    let mut harness = harness_with(db);
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness.get_by_label("Competencies").click();
    harness.run();
    harness.get_by_label("Debugging · Unassessed").click();
    harness.run();
    harness.get_by_label("Open assessment tools").click();
    harness.run();
    harness.get_by_label("Record assessment").click();
    harness.run();

    // Invalid date rejected visibly and input preserved
    harness.get_by_label("Assessed date (YYYY-MM-DD)").click();
    harness.run();
    harness
        .get_by_label("Assessed date (YYYY-MM-DD)")
        .type_text("not-a-date");
    harness.run();
    harness.get_by_label("Save assessment").click();
    harness.run();
    assert!(
        !harness
            .query_all_by_label_contains("Assessed date must be in YYYY-MM-DD format")
            .collect::<Vec<_>>()
            .is_empty()
    );
    assert!(
        assessment_service::list_assessments(harness.state().db.conn(), comp.id, true)
            .expect("list")
            .is_empty()
    );

    // Fix date, enter invalid confidence
    harness.get_by_label("Assessed date (YYYY-MM-DD)").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness
        .get_by_label("Assessed date (YYYY-MM-DD)")
        .type_text("2026-01-15");
    harness.run();

    harness.get_by_label("Confidence (1-5, optional)").click();
    harness.run();
    harness
        .get_by_label("Confidence (1-5, optional)")
        .type_text("9");
    harness.run();
    harness.get_by_label("Save assessment").click();
    harness.run();
    assert!(
        !harness
            .query_all_by_label_contains("Confidence must be between 1 and 5")
            .collect::<Vec<_>>()
            .is_empty()
    );
    assert!(
        assessment_service::list_assessments(harness.state().db.conn(), comp.id, true)
            .expect("list")
            .is_empty()
    );

    // Fix confidence and save
    harness.get_by_label("Confidence (1-5, optional)").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness
        .get_by_label("Confidence (1-5, optional)")
        .type_text("4");
    harness.run();
    harness.get_by_label("Save assessment").click();
    harness.run();
    harness.get_by_label_contains("Assessment recorded.");

    // Create evidence with description, edit it, link to assessment, verify delete blocked, unlink, delete
    harness.get_by_label("Evidence").click();
    harness.run();
    harness.get_by_label("Title").focus();
    harness.run();
    harness.get_by_label("Title").type_text("Crash trace");
    harness.run();
    harness.get_by_label("Description").focus();
    harness.run();
    harness
        .get_by_label("Description")
        .type_text("Root cause analysis");
    harness.run();
    harness.get_by_label("Save evidence").click();
    harness.run();
    harness.get_by_label_contains("Evidence saved.");

    // Edit evidence
    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Title").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Title").type_text("Crash trace v2");
    harness.run();
    harness.get_by_label("Save evidence changes").click();
    harness.run();
    harness.get_by_label_contains("Evidence updated.");

    // Link evidence on History tab
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Link evidence").click();
    harness.run();
    harness.get_by_label_contains("Evidence linked.");
    assert!(
        harness
            .query_by_label_contains("Evidence: Crash trace v2")
            .is_some()
    );

    // Linked evidence cannot be deleted on Evidence tab
    harness.get_by_label("Evidence").click();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Unlink from assessments before deleting")
            .is_some()
    );
    let ev_list = evidence_service::list_evidence(harness.state().db.conn()).expect("ev");
    assert!(evidence_service::delete_evidence(harness.state().db.conn(), ev_list[0].id).is_err());

    // Unlink and delete
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Unlink").click();
    harness.run();
    harness.get_by_label_contains("Evidence unlinked.");

    harness.get_by_label("Evidence").click();
    harness.run();
    harness.get_by_label("Delete").click();
    harness.run();
    harness.get_by_label_contains("Evidence deleted.");
    assert!(
        evidence_service::list_evidence(harness.state().db.conn())
            .expect("ev")
            .is_empty()
    );
    let _ = EvidenceType::Text;
}

#[test]
fn competency_detail_exposes_linked_knowledge_and_techniques_and_quick_add_routes_cleanly() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);

    let comp = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Linear Algebra".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("comp");
    let know = knowledge_service::create_knowledge_item(
        db.conn(),
        NewKnowledgeItem {
            title: "Mathematics".to_owned(),
            kind: KnowledgeKind::Discipline,
            description: None,
            body_md: None,
            source_uri: None,
            local_file_path: None,
        },
        &clock,
    )
    .expect("know")
    .value;
    knowledge_service::link_competency(db.conn(), know.id, comp.id, &clock).expect("link k");

    let tech = technique_service::create_technique(
        db.conn(),
        NewTechnique {
            name: "Spaced Problem Sets".to_owned(),
            description: None,
            procedure_md: None,
            source_label: None,
            source_uri: None,
        },
        &clock,
    )
    .expect("tech");
    technique_service::set_competencies(db.conn(), tech.id, &[comp.id], &clock).expect("link t");

    let mut harness = harness_with(db);
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness.get_by_label("Competencies").click();
    harness.run();
    harness.get_by_label("Linear Algebra · Unassessed").click();
    harness.run();

    // Cross-links visible and clickable
    harness.get_by_label("Mathematics (Discipline)").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Knowledge);
    assert_eq!(harness.state().state.knowledge.selected, Some(know.id));

    harness.get_by_label("Capabilities").click();
    harness.run();
    harness
        .get_by_label("Spaced Problem Sets (Proposed)")
        .click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Techniques);
    assert_eq!(harness.state().state.techniques.selected, Some(tech.id));

    // Quick Add -> Project opens Development Projects form directly
    harness.get_by_label("Quick Add").click();
    harness.run();
    harness.get_by_label("Project").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Development);
    assert_eq!(
        harness.state().state.development.tab,
        DevelopmentTab::Projects
    );
    assert!(harness.state().state.development.show_project_form);

    // Quick Add -> Assessment guides competency selection when none is selected
    harness.state_mut().state.capabilities.selected_competency = None;
    harness.get_by_label("Quick Add").click();
    harness.run();
    harness.get_by_label("Assessment").click();
    harness.run();
    harness.get_by_label("Select a competency to assess");
    harness.get_by_label("Linear Algebra").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Capabilities);
    assert_eq!(
        harness.state().state.capabilities.tab,
        CapabilityTab::Competencies
    );
    assert_eq!(
        harness.state().state.capabilities.selected_competency,
        Some(comp.id)
    );
    assert!(
        harness
            .state()
            .state
            .capabilities
            .assessment_panel
            .show_tools
    );
}

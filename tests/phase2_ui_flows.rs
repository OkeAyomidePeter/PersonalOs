mod common;

use common::{NOW_MS, TestDb};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::domain::competency::NewCompetency;
use personal_os::domain::enums::{
    CompetencyStatus, KnowledgeKind, StatusFilter, TechniqueStatus, TechniqueTrialOutcome,
};
use personal_os::domain::knowledge::{KnowledgeFilter, KnowledgeSort};
use personal_os::domain::settings::default_settings;
use personal_os::domain::technique::TechniqueFilter;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{competency_service, knowledge_service, technique_service};
use personal_os::ui::layout::render_app_shell;
use personal_os::ui::navigation::Page;

struct UiFixture {
    state: AppState,
    db: TestDb,
}

fn harness_with(mut fixture: UiFixture) -> Harness<'static, UiFixture> {
    fixture.state.onboarding.open = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 860.0))
        .build_ui_state(
            |ui, fixture: &mut UiFixture| {
                let mut services =
                    personal_os::services::ServiceContext::new(fixture.db.conn_mut());
                render_app_shell(ui, &mut fixture.state, &mut services);
            },
            fixture,
        );
    harness.run();
    harness
}

fn empty_harness() -> Harness<'static, UiFixture> {
    harness_with(UiFixture {
        state: AppState::new(default_settings(0), Vec::new()),
        db: TestDb::new(),
    })
}

fn open_page(harness: &mut Harness<'static, UiFixture>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

fn seed_competency(
    harness: &mut Harness<'static, UiFixture>,
    name: &str,
) -> personal_os::domain::ids::EntityId {
    competency_service::create_competency(
        harness.state().db.conn(),
        NewCompetency {
            name: name.to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &FixedClock::from_millis(NOW_MS),
    )
    .expect("seed competency")
    .id
}

fn create_item_through_ui(
    harness: &mut Harness<'static, UiFixture>,
    title: &str,
    kind: KnowledgeKind,
) {
    harness.get_by_label("New knowledge item").click();
    harness.run();
    harness
        .state_mut()
        .state
        .knowledge
        .dialog
        .as_mut()
        .expect("dialog")
        .kind = kind;
    harness.run();
    harness.get_by_label("Title").click();
    harness.run();
    harness.get_by_label("Title").type_text(title);
    harness.run();
    harness.get_by_label("Save knowledge item").click();
    harness.run();
    harness.run();
}

fn select_item(harness: &mut Harness<'static, UiFixture>, title: &str) {
    let id = knowledge_service::list_knowledge_items(
        harness.state().db.conn(),
        &KnowledgeFilter {
            status: StatusFilter::All,
            ..Default::default()
        },
        KnowledgeSort::Name,
    )
    .expect("list")
    .into_iter()
    .find(|item| item.title == title)
    .expect("item")
    .id;
    harness.state_mut().state.knowledge.selected = Some(id);
    harness.run();
}

#[test]
fn knowledge_page_shows_a_useful_empty_state_and_no_sample_content() {
    let mut harness = empty_harness();
    open_page(&mut harness, "Knowledge");

    harness.get_by_label("No knowledge items yet.");
    harness.get_by_label("New knowledge item");
    harness.get_by_label("Choose a type and add the first item yourself.");
    assert_eq!(harness.state().db.count("knowledge_items"), 0);
}

#[test]
fn manual_knowledge_creation_persists_title_and_type() {
    let mut harness = empty_harness();
    open_page(&mut harness, "Knowledge");
    create_item_through_ui(&mut harness, "Systems thinking", KnowledgeKind::Discipline);

    harness.get_by_label("Knowledge item saved.");
    let items = knowledge_service::list_knowledge_items(
        harness.state().db.conn(),
        &KnowledgeFilter::default(),
        KnowledgeSort::Name,
    )
    .expect("list");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Systems thinking");
    assert_eq!(items[0].kind, KnowledgeKind::Discipline);
    assert_eq!(harness.state().db.count("knowledge_relations"), 0);
}

#[test]
fn blank_knowledge_title_is_rejected_in_the_dialog() {
    let mut harness = empty_harness();
    open_page(&mut harness, "Knowledge");
    harness.get_by_label("New knowledge item").click();
    harness.run();
    harness.get_by_label("Enter a title to save.");
    harness.get_by_label("Save knowledge item").click();
    harness.run();
    assert_eq!(harness.state().db.count("knowledge_items"), 0);
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.state().state.knowledge.dialog.is_none());
}

#[test]
fn knowledge_relation_and_competency_link_are_created_through_the_ui() {
    let mut harness = empty_harness();
    seed_competency(&mut harness, "Reasoning");
    open_page(&mut harness, "Knowledge");
    create_item_through_ui(&mut harness, "Alpha", KnowledgeKind::Concept);
    create_item_through_ui(&mut harness, "Beta", KnowledgeKind::Model);

    select_item(&mut harness, "Alpha");
    harness.get_by_label("Add relation").click();
    harness.run();
    harness
        .state_mut()
        .state
        .knowledge
        .relation_dialog
        .as_mut()
        .expect("relation")
        .target = Some(
        knowledge_service::list_knowledge_items(
            harness.state().db.conn(),
            &KnowledgeFilter::default(),
            KnowledgeSort::Name,
        )
        .expect("list")
        .into_iter()
        .find(|item| item.title == "Beta")
        .expect("beta")
        .id,
    );
    harness.get_by_label("Relation label").click();
    harness.run();
    harness.get_by_label("Relation label").type_text("supports");
    harness.run();
    harness.get_by_label("Save relation").click();
    harness.run();
    eprintln!(
        "DEBUG: feedback={:?} dialog={:?}",
        harness.state().state.knowledge.feedback,
        harness.state().state.knowledge.relation_dialog
    );
    harness.get_by_label("Relation added.");
    assert_eq!(harness.state().db.count("knowledge_relations"), 1);

    harness.get_by_label("Manage competencies").click();
    harness.run();
    harness.get_by_label("Reasoning").click();
    harness.run();
    harness.get_by_label("Save links").click();
    harness.run();
    assert_eq!(harness.state().db.count("knowledge_competencies"), 1);
}

#[test]
fn techniques_page_shows_empty_state_and_manual_creation() {
    let mut harness = empty_harness();
    open_page(&mut harness, "Techniques");
    harness.get_by_label("No techniques yet.");
    harness.get_by_label("New technique");
    harness.get_by_label("Propose one without creating a task or objective.");
    assert_eq!(harness.state().db.count("techniques"), 0);

    harness.get_by_label("New technique").click();
    harness.run();
    harness.get_by_label("Name").click();
    harness.run();
    harness.get_by_label("Name").type_text("Review loop");
    harness.run();
    harness.get_by_label("Save technique").click();
    harness.run();

    harness.get_by_label("Technique saved.");
    let techniques = technique_service::list_techniques(
        harness.state().db.conn(),
        &TechniqueFilter::default(),
        personal_os::domain::technique::TechniqueSort::Name,
    )
    .expect("list");
    assert_eq!(techniques.len(), 1);
    assert_eq!(techniques[0].name, "Review loop");
    assert_eq!(techniques[0].status, TechniqueStatus::Proposed);
}

#[test]
fn trial_and_adoption_are_recorded_through_the_ui() {
    let mut harness = empty_harness();
    let competency_id = seed_competency(&mut harness, "Writing");
    open_page(&mut harness, "Techniques");

    harness.get_by_label("New technique").click();
    harness.run();
    harness.get_by_label("Name").click();
    harness.run();
    harness.get_by_label("Name").type_text("Practice loop");
    harness.run();
    harness.get_by_label("Save technique").click();
    harness.run();

    harness.get_by_label("Manage competencies").click();
    harness.run();
    harness.get_by_label("Writing").click();
    harness.run();
    harness.get_by_label("Save links").click();
    harness.run();
    assert_eq!(harness.state().db.count("technique_competencies"), 1);

    harness.get_by_label("Record trial").click();
    harness.run();
    harness.get_by_label("Trial date").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Trial date").type_text("2026-01-02");
    harness.run();
    harness.get_by_label("Save trial").click();
    harness.run();
    harness.get_by_label("Trial recorded.");
    assert_eq!(harness.state().db.count("technique_trials"), 1);

    harness.state_mut().state.techniques.feedback = None;
    harness.run();
    harness.state_mut().state.techniques.status_choice = TechniqueStatus::Adopted;
    harness.run();
    harness.get_by_label("Apply status").click();
    harness.run();
    harness.get_by_label("Technique status updated.");

    let techniques = technique_service::list_techniques(
        harness.state().db.conn(),
        &TechniqueFilter::default(),
        personal_os::domain::technique::TechniqueSort::Name,
    )
    .expect("list");
    assert_eq!(techniques[0].status, TechniqueStatus::Adopted);
    assert_eq!(techniques[0].trial_count, 1);
    let detail =
        technique_service::get_technique_detail(harness.state().db.conn(), techniques[0].id)
            .expect("detail");
    assert_eq!(detail.competencies[0].id, competency_id);
    assert_eq!(detail.trials[0].outcome, TechniqueTrialOutcome::Worked);
}

#[test]
fn e2e_03_knowledge_and_technique_flow_survives_restart() {
    let mut harness = empty_harness();
    seed_competency(&mut harness, "Reasoning");
    open_page(&mut harness, "Knowledge");
    create_item_through_ui(&mut harness, "Discipline", KnowledgeKind::Discipline);
    create_item_through_ui(&mut harness, "Concept", KnowledgeKind::Concept);
    create_item_through_ui(&mut harness, "Resource", KnowledgeKind::Resource);

    // Two knowledge relations, created manually from the selected item.
    for label in ["supports", "overlaps"] {
        harness.get_by_label("Add relation").click();
        harness.run();
        let target = knowledge_service::list_knowledge_items(
            harness.state().db.conn(),
            &KnowledgeFilter {
                status: StatusFilter::All,
                ..Default::default()
            },
            KnowledgeSort::Name,
        )
        .expect("list")
        .into_iter()
        .find(|item| item.title == "Concept")
        .expect("concept")
        .id;
        harness
            .state_mut()
            .state
            .knowledge
            .relation_dialog
            .as_mut()
            .expect("relation")
            .target = Some(target);
        harness.get_by_label("Relation label").click();
        harness.run();
        harness.get_by_label("Relation label").type_text(label);
        harness.run();
        harness.get_by_label("Save relation").click();
        harness.run();
    }
    assert_eq!(harness.state().db.count("knowledge_relations"), 2);

    open_page(&mut harness, "Techniques");
    harness.get_by_label("New technique").click();
    harness.run();
    harness.get_by_label("Name").click();
    harness.run();
    harness.get_by_label("Name").type_text("Trial technique");
    harness.run();
    harness.get_by_label("Save technique").click();
    harness.run();

    harness.get_by_label("Manage competencies").click();
    harness.run();
    harness.get_by_label("Reasoning").click();
    harness.run();
    harness.get_by_label("Save links").click();
    harness.run();

    harness.get_by_label("Record trial").click();
    harness.run();
    harness.get_by_label("Save trial").click();
    harness.run();
    harness.state_mut().state.techniques.status_choice = TechniqueStatus::Adopted;
    harness.run();
    harness.get_by_label("Apply status").click();
    harness.run();

    let knowledge_before = knowledge_service::list_knowledge_items(
        harness.state().db.conn(),
        &KnowledgeFilter {
            status: StatusFilter::All,
            ..Default::default()
        },
        KnowledgeSort::Name,
    )
    .expect("knowledge before restart");
    let techniques_before = technique_service::list_techniques(
        harness.state().db.conn(),
        &TechniqueFilter::default(),
        personal_os::domain::technique::TechniqueSort::Name,
    )
    .expect("techniques before restart");
    assert_eq!(knowledge_before.len(), 3);
    assert_eq!(techniques_before.len(), 1);
    assert_eq!(techniques_before[0].status, TechniqueStatus::Adopted);

    harness.state_mut().db.reopen();
    harness.run();

    let knowledge_after = knowledge_service::list_knowledge_items(
        harness.state().db.conn(),
        &KnowledgeFilter {
            status: StatusFilter::All,
            ..Default::default()
        },
        KnowledgeSort::Name,
    )
    .expect("knowledge after restart");
    let techniques_after = technique_service::list_techniques(
        harness.state().db.conn(),
        &TechniqueFilter::default(),
        personal_os::domain::technique::TechniqueSort::Name,
    )
    .expect("techniques after restart");
    assert_eq!(knowledge_after, knowledge_before);
    assert_eq!(techniques_after, techniques_before);
    assert_eq!(harness.state().db.count("knowledge_relations"), 2);
    assert_eq!(harness.state().db.count("knowledge_competencies"), 0);
    assert_eq!(harness.state().db.count("technique_competencies"), 1);
    assert_eq!(harness.state().db.count("technique_trials"), 1);
    assert_eq!(harness.state().state.current_page, Page::Techniques);

    let detail =
        knowledge_service::get_knowledge_detail(harness.state().db.conn(), knowledge_after[2].id)
            .expect("detail after restart");
    assert_eq!(detail.related.len(), 2);
    assert!(detail.competencies.is_empty());
}

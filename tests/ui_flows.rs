mod common;

use common::TestDb;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::domain::attribute::{AttributeFilter, AttributeSort, NewAttribute};
use personal_os::domain::competency::{CompetencyFilter, CompetencySort, NewCompetency};
use personal_os::domain::enums::{AttributeStatus, CompetencyStatus, StatusFilter};
use personal_os::domain::ids::EntityId;
use personal_os::domain::settings::default_settings;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{attribute_service, competency_service};
use personal_os::ui::layout::render_app_shell;
use personal_os::ui::navigation::Page;

struct UiFixture {
    state: AppState,
    db: TestDb,
}

fn harness_for(state: AppState) -> Harness<'static, UiFixture> {
    harness_with(UiFixture {
        state,
        db: TestDb::new(),
    })
}

fn harness_with(mut fixture: UiFixture) -> Harness<'static, UiFixture> {
    fixture.state.onboarding.open = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1180.0, 780.0))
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

fn open_capabilities() -> Harness<'static, UiFixture> {
    let mut harness = harness_for(AppState::new(default_settings(0), Vec::new()));
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness
}

#[test]
fn sidebar_navigation_changes_the_visible_page() {
    let mut harness = harness_for(AppState::new(default_settings(0), Vec::new()));
    assert_eq!(harness.state().state.current_page, Page::Overview);

    harness.get_by_label("Knowledge").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Knowledge);

    harness.get_by_label("Techniques").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Techniques);
}

#[test]
fn capabilities_show_an_empty_state_with_no_sample_content() {
    let mut harness = open_capabilities();

    assert_eq!(harness.state().state.current_page, Page::Capabilities);
    harness.get_by_label("No attributes yet.");
    harness.get_by_label("New attribute");

    harness.get_by_label("Competencies").click();
    harness.run();
    harness.get_by_label("No competencies yet.");
    harness.get_by_label("New competency");
}

#[test]
fn settings_warning_can_be_dismissed() {
    let mut harness = harness_for(AppState::new(
        default_settings(0),
        vec!["The stored theme setting was not recognised.".to_owned()],
    ));
    harness.get_by_label("Settings need attention");

    harness.get_by_label("Dismiss").click();
    harness.run();

    assert!(harness.state().state.startup_warnings.is_empty());
}

#[test]
fn new_attribute_dialog_creates_and_selects_the_attribute() {
    let mut harness = open_capabilities();

    harness.get_by_label("New attribute").click();
    harness.run();

    harness.get_by_label("Attribute name").click();
    harness.run();
    harness
        .get_by_label("Attribute name")
        .type_text("Communication");
    harness.run();
    harness.get_by_label("Save attribute").click();
    harness.run();

    let attributes = attribute_service::list_attributes(
        harness.state().db.conn(),
        AttributeFilter::default(),
        AttributeSort::Name,
    )
    .expect("list attributes");
    assert_eq!(attributes.len(), 1);
    assert_eq!(attributes[0].name, "Communication");
    assert_eq!(
        harness.state().state.capabilities.selected_attribute,
        Some(attributes[0].id)
    );
    harness.get_by_label("Attribute saved.");
}

#[test]
fn blank_attribute_name_is_rejected_in_the_dialog() {
    let mut harness = open_capabilities();

    harness.get_by_label("New attribute").click();
    harness.run();
    harness.get_by_label("Enter a name to save.");
    harness.get_by_label("Save attribute").click();
    harness.run();

    assert_eq!(harness.state().db.count("attributes"), 0);

    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.state().state.capabilities.dialog.is_none());
}

#[test]
fn new_competency_dialog_persists_an_active_competency() {
    let mut harness = open_capabilities();
    harness.get_by_label("Competencies").click();
    harness.run();

    harness.get_by_label("New competency").click();
    harness.run();
    harness.get_by_label("Competency name").click();
    harness.run();
    harness
        .get_by_label("Competency name")
        .type_text("Active listening");
    harness.run();
    harness.get_by_label("Save competency").click();
    harness.run();

    let competencies = competency_service::list_competencies(
        harness.state().db.conn(),
        CompetencyFilter::default(),
        CompetencySort::Name,
    )
    .expect("list competencies");
    assert_eq!(competencies.len(), 1);
    assert_eq!(competencies[0].name, "Active listening");
    assert!(
        competencies[0].displayed_level.is_unassessed(),
        "new competencies start unassessed"
    );
    assert_eq!(harness.state().db.count("attributes"), 0);
}

fn fixture_with_attribute(name: &str) -> (UiFixture, EntityId) {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let db = TestDb::new();
    let attribute = attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: name.to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("seed attribute");
    (
        UiFixture {
            state: AppState::new(default_settings(0), Vec::new()),
            db,
        },
        attribute.id,
    )
}

#[test]
fn archive_and_restore_attribute_through_the_ui() {
    let (fixture, attribute_id) = fixture_with_attribute("Communication");
    let mut harness = harness_with(fixture);
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("Archive attribute").click();
    harness.run();
    harness.run();

    let detail = attribute_service::get_attribute(harness.state().db.conn(), attribute_id)
        .expect("archived detail");
    assert_eq!(detail.attribute.status, AttributeStatus::Archived);
    harness.get_by_label("Attribute archived. Use the Archived filter to find it again.");

    harness
        .state_mut()
        .state
        .capabilities
        .attribute_filter
        .status = StatusFilter::Archived;
    harness.run();

    harness.get_by_label("Restore attribute").click();
    harness.run();
    harness.run();

    let detail = attribute_service::get_attribute(harness.state().db.conn(), attribute_id)
        .expect("restored detail");
    assert!(!detail.attribute.is_archived());
    harness.get_by_label("Attribute restored.");
}

#[test]
fn manage_competencies_dialog_links_then_unlinks() {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let db = TestDb::new();
    let attribute = attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: "Craft".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("attribute");
    competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Drafting".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("competency");

    let mut harness = harness_with(UiFixture {
        state: AppState::new(default_settings(0), Vec::new()),
        db,
    });
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("Manage competencies").click();
    harness.run();
    harness.get_by_label("Drafting").click();
    harness.run();
    harness.get_by_label("Save links").click();
    harness.run();
    harness.run();

    assert_eq!(harness.state().db.count("attribute_competencies"), 1);
    harness.get_by_label("Competency links updated.");
    assert_eq!(
        attribute_service::get_attribute(harness.state().db.conn(), attribute.id)
            .expect("detail")
            .competencies
            .len(),
        1
    );

    harness.get_by_label("Manage competencies").click();
    harness.run();
    harness.get_by_label("Drafting").click();
    harness.run();
    harness.get_by_label("Save links").click();
    harness.run();

    assert_eq!(harness.state().db.count("attribute_competencies"), 0);
}

#[test]
fn add_relation_dialog_creates_a_relation() {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let db = TestDb::new();
    for name in ["Alpha", "Beta"] {
        competency_service::create_competency(
            db.conn(),
            NewCompetency {
                name: name.to_owned(),
                description: None,
                status: CompetencyStatus::Active,
            },
            &clock,
        )
        .expect("competency");
    }

    let mut harness = harness_with(UiFixture {
        state: AppState::new(default_settings(0), Vec::new()),
        db,
    });
    harness.get_by_label("Capabilities").click();
    harness.run();
    harness.get_by_label("Competencies").click();
    harness.run();

    harness.get_by_label("Add relation").click();
    harness.run();
    harness.get_by_label("Related").click();
    harness.run();
    harness.get_by_label("Beta").click();
    harness.run();
    harness.get_by_label("Save relation").click();
    harness.run();
    harness.run();

    assert_eq!(harness.state().db.count("competency_relations"), 1);
    harness.get_by_label("Relation added.");
}

#[test]
fn editing_an_attribute_replaces_its_name_and_persists() {
    let (fixture, attribute_id) = fixture_with_attribute("Communication");
    let mut harness = harness_with(fixture);
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Attribute name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness
        .get_by_label("Attribute name")
        .type_text("Public speaking");
    harness.run();
    harness.get_by_label("Save attribute").click();
    harness.run();
    harness.run();

    let detail = attribute_service::get_attribute(harness.state().db.conn(), attribute_id)
        .expect("updated detail");
    assert_eq!(detail.attribute.name, "Public speaking");
    harness.get_by_label("Public speaking · 0 linked");
}

#[test]
fn duplicate_names_warn_but_do_not_block_saving() {
    let (fixture, _attribute_id) = fixture_with_attribute("Focus");
    let mut harness = harness_with(fixture);
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("New attribute").click();
    harness.run();
    harness.get_by_label("Attribute name").click();
    harness.run();
    harness.get_by_label("Attribute name").type_text("Focus");
    harness.run();

    harness
        .get_by_label("A record with this name already exists. Saving creates a separate record.");
    assert_eq!(harness.state().db.count("attributes"), 1);

    harness.get_by_label("Save attribute").click();
    harness.run();
    harness.run();
    assert_eq!(harness.state().db.count("attributes"), 2);
    harness.get_by_label("Attribute saved.");
}

#[test]
fn search_filters_distinguish_no_matches_from_an_empty_catalogue() {
    let (fixture, _attribute_id) = fixture_with_attribute("Communication");
    let mut harness = harness_with(fixture);
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("Search attributes").click();
    harness.run();
    harness.get_by_label("Search attributes").type_text("zzz");
    harness.run();

    harness.get_by_label("No attributes match the current filters.");
    assert!(
        harness
            .state()
            .state
            .capabilities
            .selected_attribute
            .is_none()
    );

    harness.get_by_label("Clear filters").click();
    harness.run();
    harness.get_by_label("Communication · 0 linked");
}

#[test]
fn linked_competencies_are_shown_as_unassessed_until_assessed() {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let mut db = TestDb::new();
    let attribute = attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: "Communication".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("attribute");
    let competency = competency_service::create_competency(
        db.conn(),
        NewCompetency {
            name: "Active listening".to_owned(),
            description: None,
            status: CompetencyStatus::Active,
        },
        &clock,
    )
    .expect("competency");
    attribute_service::set_attribute_competencies(
        db.conn_mut(),
        attribute.id,
        &[competency.id],
        &clock,
    )
    .expect("link");

    let mut harness = harness_with(UiFixture {
        state: AppState::new(default_settings(0), Vec::new()),
        db,
    });
    harness.get_by_label("Capabilities").click();
    harness.run();

    harness.get_by_label("Active listening — Unassessed");
    harness.get_by_label("0 assessed · 1 unassessed");

    harness
        .get_by_label("Active listening — Unassessed")
        .click();
    harness.run();

    assert_eq!(
        harness.state().state.capabilities.tab,
        personal_os::ui::capabilities::CapabilityTab::Competencies
    );
    assert_eq!(
        harness.state().state.capabilities.selected_competency,
        Some(competency.id)
    );
}

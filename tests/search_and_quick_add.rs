mod common;

use common::TestDb;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::domain::attribute::NewAttribute;
use personal_os::domain::settings::default_settings;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::attribute_service;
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
        .with_size(egui::vec2(1180.0, 780.0))
        .build_ui_state(
            |ui, fixture: &mut UiFixture| {
                let mut services =
                    personal_os::services::ServiceContext::new(fixture.db.conn_mut());
                render_app_shell(ui, &mut fixture.state, &mut services);
            },
            UiFixture { state, db },
        );
    harness.run();
    harness
}

#[test]
fn overview_empty_state_quick_add_and_global_search_work() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);
    let attr = attribute_service::create_attribute(
        db.conn(),
        NewAttribute {
            name: "Systems Thinking".to_owned(),
            description: None,
        },
        &clock,
    )
    .expect("create attr");

    let mut harness = harness_with(db);
    // Quick Add opens from header
    harness.get_by_label("Quick Add").click();
    harness.run();
    harness.get_by_label("Competency").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Capabilities);
    assert!(harness.state().state.capabilities.dialog.is_some());

    // Close dialog via Cancel if open, then open Global Search
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.get_by_label("Search").click();
    harness.run();
    harness.get_by_label("Query").focus();
    harness.run();
    harness.get_by_label("Query").type_text("Systems");
    harness.run();

    harness.get_by_label("[Attribute] Systems Thinking").click();
    harness.run();
    assert_eq!(
        harness.state().state.capabilities.selected_attribute,
        Some(attr.id)
    );
}

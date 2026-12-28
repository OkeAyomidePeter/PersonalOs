mod common;

use common::TestDb;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::domain::review::ReviewDraft;
use personal_os::domain::settings::{RgbColor, ThemeMode};
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::{progression_service, review_service, settings_service};
use personal_os::ui::layout::render_app_shell;
use personal_os::ui::navigation::Page;

struct UiFixture {
    state: AppState,
    db: TestDb,
}

fn build_harness(mut db: TestDb) -> Harness<'static, UiFixture> {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let loaded = settings_service::load_settings(db.conn_mut(), &clock).expect("load settings");
    let mut state = AppState::new(loaded.settings, loaded.warnings);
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
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness
}

#[test]
fn e2e_11_theme_accent_and_xp_toggle_persist_across_restart() {
    let mut db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);
    settings_service::load_settings(db.conn_mut(), &clock).expect("init settings");
    review_service::create_review(
        db.conn(),
        ReviewDraft {
            title: "Initial review".to_owned(),
            review_type: "weekly".to_owned(),
            review_date: "2026-01-01".to_owned(),
            body_md: "Starting point".to_owned(),
        },
        &clock,
    )
    .expect("seed review and xp");

    let mut harness = build_harness(db);
    // XP is visible on Overview by default
    harness.get_by_label("XP balance: 5");

    // Open Settings
    harness.get_by_label("Settings").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Settings);

    // Switch Dark -> Light
    harness.get_by_label("Light").click();
    harness.run();
    assert_eq!(harness.state().state.settings.theme_mode, ThemeMode::Light);

    // Select a preset accent
    harness.get_by_label("Emerald").click();
    harness.run();
    assert_eq!(
        harness.state().state.settings.accent,
        RgbColor::new(0x58, 0xA9, 0x82)
    );

    // Enter a custom hex accent and apply
    harness.get_by_label("Custom accent hex").focus();
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness
        .get_by_label("Custom accent hex")
        .type_text("#123456");
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness.get_by_label("Apply accent").click();
    harness.run();
    assert_eq!(
        harness.state().state.settings.accent,
        RgbColor::new(0x12, 0x34, 0x56)
    );
    // Foreground contrast remains high (>= 4.5 for WCAG AA)
    let fg = harness.state().state.settings.accent.readable_foreground();
    assert!(
        personal_os::domain::settings::contrast_ratio(harness.state().state.settings.accent, fg)
            >= 4.5
    );

    // Enter invalid hex: rejected, current accent unchanged
    harness.get_by_label("Custom accent hex").focus();
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness
        .get_by_label("Custom accent hex")
        .type_text("not-a-hex");
    personal_os::ui::theme::install_fonts(&harness.ctx);
    harness.run();
    harness.get_by_label("Apply accent").click();
    harness.run();
    assert_eq!(
        harness.state().state.settings.accent,
        RgbColor::new(0x12, 0x34, 0x56)
    );

    // Disable XP display
    harness.get_by_label("Show XP balance and events").click();
    harness.run();
    assert!(!harness.state().state.settings.xp_enabled);

    // Verify Overview no longer shows XP balance
    harness.get_by_label("Overview").click();
    harness.run();
    assert!(harness.query_by_label("XP balance: 5").is_none());

    // Simulate restart by reopening DB and reloading settings
    harness.state_mut().db.reopen();
    let reloaded =
        settings_service::load_settings(harness.state().db.conn(), &clock).expect("reload");
    assert_eq!(reloaded.settings.theme_mode, ThemeMode::Light);
    assert_eq!(reloaded.settings.accent, RgbColor::new(0x12, 0x34, 0x56));
    assert!(!reloaded.settings.xp_enabled);
    // Historical XP events are preserved in SQLite
    assert_eq!(
        progression_service::get_balance(harness.state().db.conn()).expect("balance"),
        5
    );
}

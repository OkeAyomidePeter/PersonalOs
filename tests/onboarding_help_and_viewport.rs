mod common;

use chrono::{TimeZone, Utc};
use common::TestDb;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::app_state::AppState;
use personal_os::infrastructure::clock::FixedClock;
use personal_os::services::settings_service;
use personal_os::services::time_horizon_service::build_year_snapshot;
use personal_os::ui::layout::render_app_shell;
use personal_os::ui::navigation::Page;
use personal_os::ui::theme::ThemeTokens;
use personal_os::ui::time_horizon::{TimeHorizonUi, render_time_horizon_contents};

struct UiFixture {
    state: AppState,
    db: TestDb,
}

fn build_fresh_harness(mut db: TestDb, size: egui::Vec2) -> Harness<'static, UiFixture> {
    let clock = FixedClock::from_millis(common::NOW_MS);
    let loaded = settings_service::load_settings(db.conn_mut(), &clock).expect("load settings");
    let state = AppState::new(loaded.settings, loaded.warnings);
    let mut harness = Harness::builder().with_size(size).build_ui_state(
        |ui, fixture: &mut UiFixture| {
            let mut services = personal_os::services::ServiceContext::new(fixture.db.conn_mut());
            render_app_shell(ui, &mut fixture.state, &mut services);
        },
        UiFixture { state, db },
    );
    harness.run();
    harness
}

#[test]
fn onboarding_progresses_skips_persists_and_restarts_from_help() {
    let db = TestDb::new();
    let clock = FixedClock::from_millis(common::NOW_MS);
    let mut harness = build_fresh_harness(db, egui::vec2(1180.0, 780.0));

    // Fresh install opens onboarding at Step 1 of 9 without creating domain records
    assert!(harness.state().state.onboarding.open);
    assert_eq!(harness.state().state.onboarding.step, 0);
    harness.get_by_label("Welcome to Personal OS");

    // Advance and go back
    harness.get_by_label("Continue").click();
    harness.run();
    assert_eq!(harness.state().state.onboarding.step, 1);
    harness.get_by_label("The Development Model");

    harness.get_by_label("Back").click();
    harness.run();
    assert_eq!(harness.state().state.onboarding.step, 0);

    // Skip persists onboarding_completed = true and keeps DB empty
    harness.get_by_label("Skip").click();
    harness.run();
    assert!(!harness.state().state.onboarding.open);
    assert!(harness.state().db.all_user_domain_tables_are_empty());

    harness.state_mut().db.reopen();
    let reloaded =
        settings_service::load_settings(harness.state().db.conn(), &clock).expect("reload");
    assert!(reloaded.settings.onboarding_completed);

    // Navigate to Help Centre and verify definitions + restart onboarding
    harness.get_by_label("Help").click();
    harness.run();
    assert_eq!(harness.state().state.current_page, Page::Help);
    harness.get_by_label("Help & Learning Centre");
    harness.get_by_label("IN-CUP");
    harness.get_by_label("Time Horizon");

    harness.get_by_label("Restart onboarding guide").click();
    harness.run();
    assert!(harness.state().state.onboarding.open);
    assert_eq!(harness.state().state.onboarding.step, 0);
}

#[test]
fn time_horizon_close_button_and_narrow_layout_work() {
    let db = TestDb::new();
    let mut harness = build_fresh_harness(db, egui::vec2(900.0, 620.0));
    harness.get_by_label("Skip").click();
    harness.run();

    // Open and close Time Horizon via header toggle
    assert!(!harness.state().state.time_horizon_open);
    harness.get_by_label("Time Horizon").click();
    harness.run();
    assert!(harness.state().state.time_horizon_open);

    // Simulate OS close_requested via shared viewport state
    {
        let mut shared = harness
            .state()
            .state
            .time_horizon
            .shared
            .lock()
            .expect("lock");
        shared.close_requested = true;
    }
    harness.run();
    assert!(!harness.state().state.time_horizon_open);

    // Reopen works cleanly
    harness.get_by_label("Time Horizon").click();
    harness.run();
    assert!(harness.state().state.time_horizon_open);

    // Test Close button inside Time Horizon contents
    let jan_1 = Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap();
    let mut close_clicked = false;
    let mut year = 2026;
    let mut th_harness = Harness::builder()
        .with_size(egui::vec2(740.0, 520.0))
        .build_ui_state(
            |ui, state: &mut (i32, bool)| {
                let snap = build_year_snapshot(state.0, jan_1).expect("snap");
                render_time_horizon_contents(
                    ui,
                    &snap,
                    &mut state.0,
                    egui::Color32::from_rgb(0x6B, 0x91, 0xFF),
                    ThemeTokens::for_mode(personal_os::domain::settings::ThemeMode::Light),
                    Some(&mut state.1),
                );
            },
            (year, close_clicked),
        );
    th_harness.run();
    th_harness.get_by_label("Elapsed");
    th_harness.get_by_label("Today");
    th_harness.get_by_label("Remaining");
    th_harness.get_by_label("Close").click();
    th_harness.run();
    (year, close_clicked) = *th_harness.state();
    assert_eq!(year, 2026);
    assert!(close_clicked);
    let _ = TimeHorizonUi::viewport_id();
}

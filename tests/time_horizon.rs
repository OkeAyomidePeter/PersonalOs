use chrono::{TimeZone, Utc};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use personal_os::services::time_horizon_service::{
    DayState, GRID_CELL_COUNT, YearPhase, build_year_snapshot,
};
use personal_os::ui::theme::ThemeTokens;
use personal_os::ui::time_horizon::render_time_horizon_contents;

#[test]
fn e2e_08_time_horizon_boundaries_and_ui_year_navigation() {
    let jan_1 = Utc.with_ymd_and_hms(2024, 1, 1, 12, 0, 0).unwrap();
    let leap_snap = build_year_snapshot(2024, jan_1).expect("leap snapshot");
    assert_eq!(leap_snap.cells.len(), GRID_CELL_COUNT);
    assert_eq!(
        leap_snap.cells.iter().filter(|c| c.date.is_some()).count(),
        366
    );
    assert_eq!(
        leap_snap
            .cells
            .iter()
            .filter(|c| c.state == DayState::Today)
            .count(),
        1
    );
    assert_eq!(leap_snap.phase, YearPhase::Current);

    let dec_31 = Utc.with_ymd_and_hms(2025, 12, 31, 20, 0, 0).unwrap();
    let end_snap = build_year_snapshot(2025, dec_31).expect("end snapshot");
    assert_eq!(
        end_snap.cells.iter().filter(|c| c.date.is_some()).count(),
        365
    );
    assert_eq!(end_snap.days_remaining_after_today, 0);
    assert_eq!(end_snap.total_hours_remaining, 4);

    let mut selected_year = 2024;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(720.0, 520.0))
        .build_ui_state(
            |ui, year: &mut i32| {
                let snap = build_year_snapshot(*year, jan_1).expect("snap");
                render_time_horizon_contents(
                    ui,
                    &snap,
                    year,
                    egui::Color32::from_rgb(0x6B, 0x91, 0xFF),
                    ThemeTokens::for_mode(personal_os::domain::settings::ThemeMode::Dark),
                    None,
                );
            },
            selected_year,
        );
    harness.run();
    harness.get_by_label("Time Horizon — 2024");

    harness.get_by_label("Next >").click();
    harness.run();
    selected_year = *harness.state();
    assert_eq!(selected_year, 2025);
    harness.get_by_label("Time Horizon — 2025");

    harness.get_by_label("< Prev").click();
    harness.run();
    assert_eq!(*harness.state(), 2024);
}

use std::sync::{Arc, Mutex};

use chrono::{Datelike, Local};

use crate::domain::settings::RgbColor;
use crate::services::time_horizon_service::{
    DayState, GRID_COLUMNS, GRID_ROWS, YearSnapshot, build_year_snapshot, format_remaining_time,
};
use crate::ui::components::buttons::secondary_button;
use crate::ui::components::cards::section_panel;
use crate::ui::theme::{Spacing, ThemeTokens, Typography, to_color32};

#[derive(Debug)]
pub struct TimeHorizonShared {
    pub selected_year: i32,
    pub close_requested: bool,
}

#[derive(Debug, Clone)]
pub struct TimeHorizonUi {
    pub selected_year: i32,
    pub shared: Arc<Mutex<TimeHorizonShared>>,
}

impl Default for TimeHorizonUi {
    fn default() -> Self {
        let year = Local::now().year();
        Self {
            selected_year: year,
            shared: Arc::new(Mutex::new(TimeHorizonShared {
                selected_year: year,
                close_requested: false,
            })),
        }
    }
}

impl TimeHorizonUi {
    pub fn viewport_id() -> egui::ViewportId {
        egui::ViewportId::from_hash_of("personal-os-time-horizon")
    }
}

pub fn render_time_horizon_viewport(
    ctx: &egui::Context,
    open: &mut bool,
    ui_state: &mut TimeHorizonUi,
    accent: RgbColor,
    tokens: ThemeTokens,
) {
    if !*open {
        return;
    }

    if let Ok(mut shared) = ui_state.shared.lock() {
        if shared.close_requested {
            shared.close_requested = false;
            *open = false;
            return;
        }
        ui_state.selected_year = shared.selected_year;
    }

    let now_local = Local::now();
    let snapshot = match build_year_snapshot(ui_state.selected_year, now_local) {
        Ok(s) => s,
        Err(_) => return,
    };

    let viewport_id = TimeHorizonUi::viewport_id();
    let shared_handle = Arc::clone(&ui_state.shared);
    let accent_c = to_color32(accent);
    let parent_ctx = ctx.clone();

    ctx.show_viewport_deferred(
        viewport_id,
        egui::ViewportBuilder::default()
            .with_title("Time Horizon")
            .with_inner_size([740.0, 520.0])
            .with_min_inner_size([480.0, 360.0]),
        move |ui, class| {
            if class == egui::ViewportClass::EmbeddedWindow {
                let mut yr = shared_handle
                    .lock()
                    .map(|g| g.selected_year)
                    .unwrap_or(snapshot.year);
                let mut close_clicked = false;
                render_time_horizon_contents(
                    ui,
                    &snapshot,
                    &mut yr,
                    accent_c,
                    tokens,
                    Some(&mut close_clicked),
                );
                if let Ok(mut g) = shared_handle.lock() {
                    g.selected_year = yr;
                    if close_clicked {
                        g.close_requested = true;
                        parent_ctx.request_repaint();
                    }
                }
            } else {
                if ui.ctx().input(|i| i.viewport().close_requested()) {
                    if let Ok(mut g) = shared_handle.lock() {
                        g.close_requested = true;
                    }
                    parent_ctx.request_repaint();
                    return;
                }

                let mut close_clicked = false;
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(tokens.bg)
                            .inner_margin(egui::Margin::same(20)),
                    )
                    .show(ui, |ui| {
                        let mut yr = shared_handle
                            .lock()
                            .map(|g| g.selected_year)
                            .unwrap_or(snapshot.year);
                        render_time_horizon_contents(
                            ui,
                            &snapshot,
                            &mut yr,
                            accent_c,
                            tokens,
                            Some(&mut close_clicked),
                        );
                        if let Ok(mut g) = shared_handle.lock() {
                            g.selected_year = yr;
                        }
                    });

                if close_clicked {
                    if let Ok(mut g) = shared_handle.lock() {
                        g.close_requested = true;
                    }
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    parent_ctx.request_repaint();
                } else {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_secs(60));
                }
            }
        },
    );
}

pub fn render_time_horizon_contents(
    ui: &mut egui::Ui,
    snapshot: &YearSnapshot,
    selected_year: &mut i32,
    accent: egui::Color32,
    tokens: ThemeTokens,
    close_clicked: Option<&mut bool>,
) {
    ui.horizontal(|ui| {
        ui.label(Typography::page_title(
            format!("Time Horizon — {}", snapshot.year),
            tokens,
        ));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(close_flag) = close_clicked
                && secondary_button(ui, "Close", tokens).clicked()
            {
                *close_flag = true;
            }
            if secondary_button(ui, "Next >", tokens).clicked() {
                *selected_year = selected_year.saturating_add(1);
            }
            if secondary_button(ui, "Current", tokens).clicked() {
                *selected_year = Local::now().year();
            }
            if secondary_button(ui, "< Prev", tokens).clicked() {
                *selected_year = selected_year.saturating_sub(1);
            }
        });
    });

    ui.add_space(Spacing::SM);
    section_panel(ui, tokens, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(Typography::mono(format_remaining_time(snapshot), tokens));
            ui.label(Typography::muted("·", tokens));
            ui.label(Typography::mono(
                format!("{:.1}% elapsed", snapshot.percent_elapsed),
                tokens,
            ));
            ui.label(Typography::muted("·", tokens));
            ui.label(Typography::muted(
                format!(
                    "{} days elapsed, {} days remaining after today",
                    snapshot.days_elapsed, snapshot.days_remaining_after_today
                ),
                tokens,
            ));
        });
    });

    ui.add_space(Spacing::MD);

    let elapsed_fill = tokens.tile_mint;
    let future_fill = tokens.surface_raised;

    section_panel(ui, tokens, |ui| {
        let avail = ui.available_size();
        let tall = avail.y > avail.x;
        let (vis_cols, vis_rows) = if tall {
            (GRID_ROWS, GRID_COLUMNS)
        } else {
            (GRID_COLUMNS, GRID_ROWS)
        };
        let gap = 2.5;
        let max_cell_w = (avail.x - 16.0) / vis_cols as f32 - gap;
        let max_cell_h = (avail.y - 16.0).max(160.0) / vis_rows as f32 - gap;
        let cell_size = max_cell_w.min(max_cell_h).clamp(6.0, 28.0);
        let width = vis_cols as f32 * (cell_size + gap);
        let height = vis_rows as f32 * (cell_size + gap);
        egui::ScrollArea::both().show(ui, |ui| {
            let (rect, _response) =
                ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());

            let painter = ui.painter();

            for col in 0..GRID_COLUMNS {
                for row in 0..GRID_ROWS {
                    let cell = snapshot.cell_at(col, row);
                    let (draw_col, draw_row) = if tall { (row, col) } else { (col, row) };
                    let x = rect.min.x + draw_col as f32 * (cell_size + gap);
                    let y = rect.min.y + draw_row as f32 * (cell_size + gap);
                    let cell_rect = egui::Rect::from_min_size(
                        egui::pos2(x, y),
                        egui::vec2(cell_size, cell_size),
                    );

                    match cell.state {
                        DayState::Blank => {}
                        DayState::Elapsed => {
                            painter.rect_filled(cell_rect, 0.0, elapsed_fill);
                            painter.rect_stroke(
                                cell_rect,
                                0.0,
                                egui::Stroke::new(1.0, tokens.border_strong),
                                egui::StrokeKind::Inside,
                            );
                        }
                        DayState::Today => {
                            painter.rect_filled(cell_rect, 0.0, accent);
                            painter.rect_stroke(
                                cell_rect,
                                0.0,
                                egui::Stroke::new(2.0, tokens.text_primary),
                                egui::StrokeKind::Outside,
                            );
                        }
                        DayState::Remaining => {
                            painter.rect_filled(cell_rect, 0.0, future_fill);
                            painter.rect_stroke(
                                cell_rect,
                                0.0,
                                egui::Stroke::new(1.0, tokens.border_subtle),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }

                    if let Some(date) = cell.date {
                        let state_label = match cell.state {
                            DayState::Elapsed => "Elapsed",
                            DayState::Today => "Today",
                            DayState::Remaining => "Remaining",
                            DayState::Blank => "",
                        };
                        let tip = format!("{date} ({state_label})");
                        let resp = ui.interact(
                            cell_rect,
                            ui.scope_id().with(("th-cell", col, row)),
                            egui::Sense::hover(),
                        );
                        resp.on_hover_text(tip);
                    }
                }
            }
        });

        ui.add_space(Spacing::MD);
        ui.horizontal_wrapped(|ui| {
            legend_swatch(ui, elapsed_fill, None, "Elapsed", tokens);
            ui.add_space(Spacing::MD);
            legend_swatch(ui, accent, Some(tokens.text_primary), "Today", tokens);
            ui.add_space(Spacing::MD);
            legend_swatch(
                ui,
                future_fill,
                Some(tokens.border_subtle),
                "Remaining",
                tokens,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(Typography::caption(
                    "Time position only — not a judgement of productivity.",
                    tokens,
                ));
            });
        });
    });
}

fn legend_swatch(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    border: Option<egui::Color32>,
    label: &str,
    tokens: ThemeTokens,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(11.0, 11.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 2.0, fill);
    if let Some(stroke_color) = border {
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, stroke_color),
            egui::StrokeKind::Inside,
        );
    }
    ui.label(Typography::caption(label, tokens));
}

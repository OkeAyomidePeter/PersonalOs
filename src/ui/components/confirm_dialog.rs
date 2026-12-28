use crate::ui::components::buttons::{danger_button, secondary_button};
use crate::ui::theme::{Spacing, ThemeTokens, Typography};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmOutcome {
    Pending,
    Confirmed,
    Cancelled,
}

pub fn confirm_dialog(
    ctx: &egui::Context,
    _id: &str,
    title: &str,
    body: &str,
    confirm_label: &str,
    tokens: ThemeTokens,
) -> ConfirmOutcome {
    let mut outcome = ConfirmOutcome::Pending;
    let mut open = true;
    egui::Window::new(title)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(400.0);
            ui.label(Typography::muted(body, tokens));
            ui.add_space(Spacing::LG);
            ui.horizontal(|ui| {
                if secondary_button(ui, "Cancel", tokens).clicked() {
                    outcome = ConfirmOutcome::Cancelled;
                }
                if danger_button(ui, confirm_label, tokens).clicked() {
                    outcome = ConfirmOutcome::Confirmed;
                }
            });
        });
    if !open && outcome == ConfirmOutcome::Pending {
        outcome = ConfirmOutcome::Cancelled;
    }
    outcome
}

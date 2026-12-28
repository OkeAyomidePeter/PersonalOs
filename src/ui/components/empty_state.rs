use egui::{CornerRadius, Stroke};

use crate::domain::settings::RgbColor;
use crate::ui::components::buttons::primary_button;
use crate::ui::icons::{Icon, icon_widget};
use crate::ui::theme::{OUTLINE_WIDTH, Spacing, ThemeTokens, Typography};

pub fn empty_state_panel(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    description: &str,
    action_label: Option<&str>,
    accent: RgbColor,
    tokens: ThemeTokens,
) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(tokens.surface)
        .corner_radius(CornerRadius::ZERO)
        .stroke(Stroke::new(OUTLINE_WIDTH, tokens.border_strong))
        .shadow(egui::Shadow {
            offset: [4, 4],
            blur: 0,
            spread: 0,
            color: tokens.shadow,
        })
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                icon_widget(ui, icon, 16.0, tokens.text_primary);
                ui.add_space(Spacing::SM);
                ui.label(Typography::card_title(title, tokens));
            });
            ui.add_space(Spacing::XS);
            ui.label(Typography::muted(description, tokens));
            if let Some(cta) = action_label {
                ui.add_space(Spacing::MD);
                if primary_button(ui, cta, accent).clicked() {
                    clicked = true;
                }
            }
        });
    clicked
}

use egui::{Color32, CornerRadius, Stroke};

use crate::ui::theme::{OUTLINE_WIDTH, Spacing, ThemeTokens, Typography, heading_font};

pub fn page_header(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    tokens: ThemeTokens,
    actions: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(Typography::page_title(title, tokens));
            ui.add_space(2.0);
            ui.label(Typography::muted(subtitle, tokens));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), actions);
    });
    ui.add_space(Spacing::MD);
    ui.separator();
    ui.add_space(Spacing::LG);
}

pub fn section_panel(
    ui: &mut egui::Ui,
    tokens: ThemeTokens,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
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
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

pub fn colored_metric_tile(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    detail: Option<&str>,
    bg: Color32,
    tokens: ThemeTokens,
) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::ZERO)
        .stroke(Stroke::new(OUTLINE_WIDTH, tokens.border_strong))
        .shadow(egui::Shadow {
            offset: [4, 4],
            blur: 0,
            spread: 0,
            color: tokens.shadow,
        })
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(label)
                    .font(egui::FontId::proportional(12.0))
                    .strong()
                    .color(tokens.tile_text),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(value)
                    .font(heading_font(22.0))
                    .strong()
                    .color(tokens.tile_text),
            );
            if let Some(sub) = detail {
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(sub)
                        .font(egui::FontId::proportional(11.0))
                        .color(tokens.tile_text),
                );
            }
        });
}

pub fn metric_tile(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    detail: Option<&str>,
    tokens: ThemeTokens,
) {
    colored_metric_tile(ui, label, value, detail, tokens.surface, tokens);
}

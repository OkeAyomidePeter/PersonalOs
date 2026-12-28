use egui::{CornerRadius, Stroke};

use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

pub fn badge(
    ui: &mut egui::Ui,
    label: &str,
    tone: BadgeTone,
    accent: egui::Color32,
    tokens: ThemeTokens,
) {
    let color = match tone {
        BadgeTone::Neutral => tokens.text_muted,
        BadgeTone::Accent => accent,
        BadgeTone::Success => tokens.success,
        BadgeTone::Warning => tokens.warning,
        BadgeTone::Danger => tokens.danger,
    };
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(CornerRadius::ZERO)
        .stroke(Stroke::new(2.0, color))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).small().strong().color(color));
        });
}

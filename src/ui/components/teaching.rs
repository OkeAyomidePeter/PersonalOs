use eframe::egui;

use crate::domain::enums::{CompetencyStatus, KnowledgeKind};
use crate::ui::theme::{Spacing, ThemeTokens};

pub const CONFIDENCE_HELP: &str = "How sure you are of this rating; 1 is a guess, 5 is very sure.";
pub const WEIGHT_HELP: &str = "A note of relative importance. It does not calculate a score.";

pub fn level_definition(level: u8) -> &'static str {
    match level {
        0 => "0 Unassessed: No demonstrated assessment is recorded.",
        1 => "1 Foundational: Can explain or perform basic elements with substantial support.",
        2 => "2 Functional: Can perform routine examples with limited support.",
        3 => "3 Proficient: Can perform independently in normal contexts.",
        4 => "4 Advanced: Can handle complexity, adapt, and explain trade-offs.",
        5 => {
            "5 Specialist / Expert: Demonstrates reliable depth, transfer, and judgement across difficult contexts."
        }
        _ => "",
    }
}

pub fn competency_status_help(status: CompetencyStatus) -> &'static str {
    match status {
        CompetencyStatus::Active => "Active: working on it.",
        CompetencyStatus::Maintenance => "Maintenance: keeping it up.",
        CompetencyStatus::Dormant => "Dormant: set aside for now.",
        CompetencyStatus::Archived => "Archived: no longer active.",
    }
}

pub fn knowledge_type_help(kind: KnowledgeKind) -> &'static str {
    match kind {
        KnowledgeKind::Discipline => "Discipline: a broad field of study.",
        KnowledgeKind::Concept => "Concept: a specific idea, principle, or term.",
        KnowledgeKind::Model => "Model: a framework or representation used to explain or reason.",
        KnowledgeKind::Resource => "Resource: a book, course, article, or reference.",
        KnowledgeKind::Note => "Note: a personal observation, summary, or working note.",
    }
}

pub fn connection_chip(ui: &mut egui::Ui, label: &str, tokens: ThemeTokens) -> bool {
    let btn = egui::Button::new(
        egui::RichText::new(label)
            .small()
            .color(tokens.text_primary),
    )
    .fill(tokens.surface_raised)
    .stroke(egui::Stroke::new(2.0, tokens.border_strong))
    .corner_radius(egui::CornerRadius::ZERO);
    ui.add(btn).on_hover_text("Click to open").clicked()
}

pub fn teaching_empty_state(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    example: &str,
    button_label: &str,
    tokens: ThemeTokens,
) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(tokens.surface)
        .stroke(egui::Stroke::new(
            crate::ui::theme::OUTLINE_WIDTH,
            tokens.border_strong,
        ))
        .corner_radius(egui::CornerRadius::ZERO)
        .inner_margin(egui::Margin::same(Spacing::LG as i8))
        .show(ui, |ui| {
            ui.set_max_width(560.0);
            ui.label(
                egui::RichText::new(title)
                    .strong()
                    .color(tokens.text_primary),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new(description).color(tokens.text_muted));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("Example: {example}"))
                    .small()
                    .color(tokens.text_muted),
            );
            ui.add_space(Spacing::SM);
            if ui.button(button_label).clicked() {
                clicked = true;
            }
            ui.add_space(Spacing::SM);
            how_it_fits_together(ui, tokens);
        });
    clicked
}

pub fn how_it_fits_together(ui: &mut egui::Ui, tokens: ThemeTokens) {
    egui::CollapsingHeader::new("See how it fits together")
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(
                    "I use a technique on a project, that produces evidence, and the evidence supports an assessment of a competency.",
                )
                .small()
                .color(tokens.text_muted),
            );
            ui.add_space(6.0);
            egui::Grid::new("how_it_fits_together_grid")
                .num_columns(2)
                .spacing([16.0, 4.0])
                .show(ui, |ui| {
                    let rows = [
                        ("Attribute", "Looking after a home"),
                        ("Skill", "Cooking everyday meals"),
                        ("Knowledge", "How heat changes food"),
                        ("Method", "Prepare all ingredients before turning on the cooker"),
                        ("Project", "Cooking dinner for the family for a month"),
                        ("Proof", "A photo and a short note about a meal that went well"),
                        ("Assessment", "Shown in practice, level 2 (Functional)"),
                        ("What good looks like", "\"Times it well\": everything is ready at about the same time"),
                    ];
                    for (kind, example) in rows {
                        ui.label(egui::RichText::new(kind).small().strong().color(tokens.text_primary));
                        ui.label(egui::RichText::new(example).small().color(tokens.text_muted));
                        ui.end_row();
                    }
                });
        });
}

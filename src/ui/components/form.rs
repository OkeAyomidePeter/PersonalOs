use chrono::Local;
use egui::{CornerRadius, Stroke};

use crate::domain::settings::RgbColor;
use crate::ui::components::buttons::{primary_button, secondary_button};
use crate::ui::theme::{Spacing, ThemeTokens, Typography};

/// Outcome returned by [`form_dialog`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormDialogAction {
    None,
    Save,
    Cancel,
}

/// Configuration for [`form_dialog`].
pub struct FormDialogConfig<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub save_label: &'a str,
    pub save_enabled: bool,
    pub disabled_reason: Option<&'a str>,
    pub accent: RgbColor,
    pub tokens: ThemeTokens,
}

/// Render a modal dialog using `egui::Modal` so the background is dimmed and
/// interaction behind it is blocked. The title and footer stay visible while
/// the body scrolls.
pub fn form_dialog(
    ctx: &egui::Context,
    config: FormDialogConfig<'_>,
    body: impl FnOnce(&mut egui::Ui),
) -> FormDialogAction {
    let mut action = FormDialogAction::None;
    let tokens = config.tokens;

    let modal = egui::Modal::new(egui::Id::unique(config.id)).frame(
        egui::Frame::new()
            .fill(tokens.surface)
            .corner_radius(CornerRadius::ZERO)
            .stroke(Stroke::new(
                crate::ui::theme::OUTLINE_WIDTH,
                tokens.border_strong,
            ))
            .inner_margin(egui::Margin::same(20)),
    );

    let max_w = (ctx.content_rect().width() - 32.0).clamp(280.0, 580.0);
    let _response = modal.show(ctx, |ui| {
        ui.set_min_width(max_w.min(440.0));
        ui.set_max_width(max_w);

        ui.label(Typography::section_heading(config.title, tokens));
        ui.add_space(Spacing::SM);
        ui.separator();
        ui.add_space(Spacing::SM);

        let max_body_height = (ctx.content_rect().height() - 210.0).max(180.0);
        egui::ScrollArea::vertical()
            .max_height(max_body_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                body(ui);
            });

        ui.add_space(Spacing::SM);
        ui.separator();
        ui.add_space(Spacing::SM);

        ui.horizontal(|ui| {
            if let Some(reason) = config.disabled_reason
                && !config.save_enabled
            {
                ui.label(Typography::caption(reason, tokens));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if secondary_button(ui, "Cancel", tokens).clicked() {
                    action = FormDialogAction::Cancel;
                }
                ui.add_enabled_ui(config.save_enabled, |ui| {
                    if primary_button(ui, config.save_label, config.accent).clicked() {
                        action = FormDialogAction::Save;
                    }
                });
            });
        });
    });

    action
}

/// Single-column form field: label above, required marker, optional one-line
/// help text, control, and inline error text directly underneath.
pub fn form_field(
    ui: &mut egui::Ui,
    label: &str,
    required: bool,
    help: Option<&str>,
    error: Option<&str>,
    tokens: ThemeTokens,
    control: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let lbl = if required {
        ui.horizontal(|ui| {
            let lbl = ui.label(egui::RichText::new(label).strong());
            ui.label(egui::RichText::new("*").color(tokens.danger).strong());
            lbl
        })
        .inner
    } else {
        ui.label(egui::RichText::new(label).strong())
    };
    if let Some(help_text) = help {
        ui.label(Typography::caption(help_text, tokens));
    }
    let response = control(ui).labelled_by(lbl.id);
    if let Some(err_text) = error {
        ui.label(egui::RichText::new(err_text).small().color(tokens.danger));
    }
    ui.add_space(Spacing::SM);
    response
}

/// Validated date input with a "Today" button (no technical format jargon).
pub fn date_field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    help: Option<&str>,
    error: Option<&str>,
    tokens: ThemeTokens,
) {
    form_field(ui, label, false, help, error, tokens, |ui| {
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text("e.g. 2026-12-24")
                    .desired_width(150.0),
            );
            if secondary_button(ui, "Today", tokens).clicked() {
                *value = Local::now().format("%Y-%m-%d").to_string();
            }
            edit
        })
        .inner
    });
}

/// Configuration for [`choice_field`].
pub struct ChoiceFieldConfig<'a, T> {
    pub id_salt: &'a str,
    pub label: &'a str,
    pub options: &'a [T],
    pub tokens: ThemeTokens,
}

/// Fixed-choice selector with a one-line description of the selected option
/// underneath.
pub fn choice_field<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    config: ChoiceFieldConfig<'_, T>,
    selected: &mut T,
    label_of: impl Fn(T) -> &'static str,
    description_of: impl Fn(T) -> &'static str,
) {
    let lbl = ui.label(egui::RichText::new(config.label).strong());
    egui::ComboBox::from_id_salt(config.id_salt)
        .selected_text(label_of(*selected))
        .show_ui(ui, |ui| {
            for &opt in config.options {
                ui.selectable_value(selected, opt, label_of(opt));
            }
        })
        .response
        .labelled_by(lbl.id);
    let desc = description_of(*selected);
    if !desc.is_empty() {
        ui.label(Typography::caption(desc, config.tokens));
    }
    ui.add_space(Spacing::SM);
}

/// Collapsible section for optional fields. Opens automatically when editing
/// a record that already has values in those fields.
pub fn more_details(
    ui: &mut egui::Ui,
    id_salt: &str,
    default_open: bool,
    contents: impl FnOnce(&mut egui::Ui),
) {
    egui::CollapsingHeader::new("More details")
        .id_salt(id_salt)
        .default_open(default_open)
        .show(ui, |ui| {
            ui.add_space(Spacing::XS);
            contents(ui);
        });
    ui.add_space(Spacing::SM);
}

/// File chooser field backed by the native OS file dialog (`rfd`).
pub fn file_picker_field(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    help: Option<&str>,
    tokens: ThemeTokens,
) {
    form_field(ui, label, false, help, None, tokens, |ui| {
        ui.horizontal(|ui| {
            let edit = ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text("No file chosen")
                    .desired_width(280.0),
            );
            if secondary_button(ui, "Choose file...", tokens).clicked()
                && let Some(path) = rfd::FileDialog::new().pick_file()
            {
                *value = path.display().to_string();
            }
            if !value.trim().is_empty() && secondary_button(ui, "Clear", tokens).clicked() {
                value.clear();
            }
            edit
        })
        .inner
    });
}

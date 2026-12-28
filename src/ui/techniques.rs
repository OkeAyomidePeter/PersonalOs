use std::collections::BTreeSet;

use crate::domain::enums::{TechniqueStatus, TechniqueTrialOutcome};
use crate::domain::ids::EntityId;
use crate::domain::technique::{
    NewTechnique, NewTechniqueTrial, Technique, TechniqueDetail, TechniqueFilter, TechniqueSort,
    UpdateTechnique,
};
use crate::errors::AppError;
use crate::infrastructure::clock::{Clock, SystemClock, datetime_to_millis};
use crate::services::{ServiceContext, competency_service, technique_service};
use crate::ui::components::form::{
    FormDialogAction, FormDialogConfig, form_dialog, form_field, more_details,
};
use crate::ui::feedback::{Candidate, Feedback, format_date_utc, render_feedback, status_badge};
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone)]
pub struct TechniqueDialog {
    pub id: Option<EntityId>,
    pub name: String,
    pub description: String,
    pub procedure_md: String,
    pub source_label: String,
    pub source_uri: String,
    pub error: Option<String>,
}

impl TechniqueDialog {
    pub fn new() -> Self {
        Self {
            id: None,
            name: String::new(),
            description: String::new(),
            procedure_md: String::new(),
            source_label: String::new(),
            source_uri: String::new(),
            error: None,
        }
    }

    pub fn edit(technique: &Technique) -> Self {
        Self {
            id: Some(technique.id),
            name: technique.name.clone(),
            description: technique.description.clone().unwrap_or_default(),
            procedure_md: technique.procedure_md.clone().unwrap_or_default(),
            source_label: technique.source_label.clone().unwrap_or_default(),
            source_uri: technique.source_uri.clone().unwrap_or_default(),
            error: None,
        }
    }

    fn title(&self) -> &'static str {
        if self.id.is_some() {
            "Edit technique"
        } else {
            "New technique"
        }
    }
}

impl Default for TechniqueDialog {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct TrialDialog {
    pub technique_id: EntityId,
    pub date_text: String,
    pub context: String,
    pub outcome: TechniqueTrialOutcome,
    pub notes: String,
    pub allow_future: bool,
    pub error: Option<String>,
}

impl TrialDialog {
    pub fn new(technique_id: EntityId) -> Self {
        Self {
            technique_id,
            date_text: today_text(),
            context: String::new(),
            outcome: TechniqueTrialOutcome::Worked,
            notes: String::new(),
            allow_future: false,
            error: None,
        }
    }

    fn trial_at_ms(&self) -> Result<i64, AppError> {
        let date =
            chrono::NaiveDate::parse_from_str(self.date_text.trim(), "%Y-%m-%d").map_err(|_| {
                crate::errors::ValidationError::InvalidFormat {
                    field: "trial date",
                    reason: "use YYYY-MM-DD".to_owned(),
                }
            })?;
        let instant = date
            .and_hms_opt(0, 0, 0)
            .map(|naive| chrono::DateTime::from_naive_utc_and_offset(naive, chrono::Utc))
            .ok_or(crate::errors::ValidationError::InvalidFormat {
                field: "trial date",
                reason: "date is outside the supported range".to_owned(),
            })?;
        Ok(datetime_to_millis(instant))
    }
}

fn today_text() -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(SystemClock.now_ms())
        .map(|instant| instant.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
pub struct LinkDialog {
    pub technique_id: EntityId,
    pub selected: BTreeSet<EntityId>,
    pub candidates: Vec<Candidate>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TechniquesUi {
    pub filter: TechniqueFilter,
    pub sort: TechniqueSort,
    pub selected: Option<EntityId>,
    pub status_choice: TechniqueStatus,
    pub dialog: Option<TechniqueDialog>,
    pub trial_dialog: Option<TrialDialog>,
    pub link_dialog: Option<LinkDialog>,
    pub feedback: Option<Feedback>,
}

pub fn render_techniques(
    ui: &mut egui::Ui,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.heading("Techniques");
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(
            "Methods you propose, test, adopt, reject, or retire. Trials are append-only history.",
        )
        .color(tokens.text_muted),
    );
    ui.add_space(16.0);

    render_feedback(ui, &mut techniques.feedback, tokens);

    let items = match technique_service::list_techniques(
        services.db(),
        &techniques.filter,
        techniques.sort,
    ) {
        Ok(items) => items,
        Err(error) => {
            techniques.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    ensure_selection(techniques, &items);

    ui.horizontal_wrapped(|ui| {
        let search_label = ui.label("Search techniques");
        let response = ui.add(
            egui::TextEdit::singleline(&mut techniques.filter.search)
                .hint_text("Find by name or description")
                .desired_width(230.0),
        );
        response.labelled_by(search_label.id);

        let status_label = ui.label("Status");
        egui::ComboBox::from_id_salt("technique_status_filter")
            .selected_text(
                techniques
                    .filter
                    .status
                    .map_or("Active lifecycle".to_owned(), |status| {
                        status.label().to_owned()
                    }),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut techniques.filter.status, None, "Active lifecycle");
                for status in TechniqueStatus::ALL {
                    ui.selectable_value(
                        &mut techniques.filter.status,
                        Some(status),
                        status.label(),
                    );
                }
            })
            .response
            .labelled_by(status_label.id);

        let sort_label = ui.label("Sort");
        egui::ComboBox::from_id_salt("technique_sort")
            .selected_text(techniques.sort.label())
            .show_ui(ui, |ui| {
                for sort in TechniqueSort::ALL {
                    ui.selectable_value(&mut techniques.sort, sort, sort.label());
                }
            })
            .response
            .labelled_by(sort_label.id);

        if ui.button("Clear filters").clicked() {
            techniques.filter = TechniqueFilter::default();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("New technique").clicked() {
                techniques.dialog = Some(TechniqueDialog::new());
            }
        });
    });
    ui.add_space(12.0);

    ui.columns(2, |columns| {
        render_list(&mut columns[0], techniques, &items, tokens);
        render_detail(&mut columns[1], techniques, services, tokens);
    });

    render_technique_dialog(ui.ctx(), techniques, services, tokens);
    render_trial_dialog(ui.ctx(), techniques, services, tokens);
    render_link_dialog(ui.ctx(), techniques, services, tokens);
}

fn ensure_selection(
    techniques: &mut TechniquesUi,
    items: &[crate::domain::technique::TechniqueSummary],
) {
    if items.is_empty() {
        techniques.selected = None;
    } else if !items
        .iter()
        .any(|item| Some(item.id) == techniques.selected)
    {
        techniques.selected = Some(items[0].id);
    }
}

fn render_list(
    ui: &mut egui::Ui,
    techniques: &mut TechniquesUi,
    items: &[crate::domain::technique::TechniqueSummary],
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new("Techniques").strong());
    ui.add_space(4.0);
    if items.is_empty() {
        if filter_is_active(&techniques.filter) {
            ui.label(
                egui::RichText::new("No techniques match the current filters.")
                    .color(tokens.text_muted),
            );
        } else {
            ui.label(egui::RichText::new("No techniques yet.").color(tokens.text_muted));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Propose one without creating a task or objective.")
                    .small()
                    .color(tokens.text_muted),
            );
        }
        return;
    }

    for item in items {
        let label = format!(
            "{} · {} · {} trials",
            item.name,
            item.status.label(),
            item.trial_count
        );
        if ui
            .add_sized(
                [ui.available_width(), 40.0],
                egui::Button::new(label)
                    .selected(Some(item.id) == techniques.selected)
                    .wrap(),
            )
            .clicked()
        {
            techniques.selected = Some(item.id);
        }
    }
}

fn filter_is_active(filter: &TechniqueFilter) -> bool {
    filter.status.is_some() || !filter.search.trim().is_empty() || !filter.competency_ids.is_empty()
}

fn render_detail(
    ui: &mut egui::Ui,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(id) = techniques.selected else {
        ui.label(
            egui::RichText::new("Select a technique to view its details.").color(tokens.text_muted),
        );
        return;
    };
    let detail = match technique_service::get_technique_detail(services.db(), id) {
        Ok(detail) => detail,
        Err(error) => {
            techniques.selected = None;
            techniques.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    render_technique_detail(ui, techniques, services, &detail, tokens);
}

fn render_technique_detail(
    ui: &mut egui::Ui,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    detail: &TechniqueDetail,
    tokens: ThemeTokens,
) {
    let technique = &detail.technique;
    ui.horizontal_wrapped(|ui| {
        ui.heading(&technique.name);
        status_badge(
            ui,
            technique.status.label(),
            !is_active(technique.status),
            tokens,
        );
    });
    if let Some(description) = &technique.description {
        ui.add_space(6.0);
        ui.label(description);
    }
    if let Some(label) = &technique.source_label {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("Source: {label}")).small());
    }
    if let Some(uri) = &technique.source_uri {
        ui.label(egui::RichText::new(format!("Source URL: {uri}")).small());
        if ui.button("Open source URL").clicked()
            && let Some(openable) = Technique::validate_source_uri(Some(uri)).ok().flatten()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(openable));
        }
    }

    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Edit technique").clicked() {
            techniques.dialog = Some(TechniqueDialog::edit(technique));
        }
        let status_label = ui.label("Change status");
        egui::ComboBox::from_id_salt("technique_status_change")
            .selected_text(techniques.status_choice.label())
            .show_ui(ui, |ui| {
                for status in TechniqueStatus::ALL {
                    ui.selectable_value(&mut techniques.status_choice, status, status.label());
                }
            })
            .response
            .labelled_by(status_label.id);
        if ui.button("Apply status").clicked() {
            let result = technique_service::set_status(
                services.db(),
                technique.id,
                techniques.status_choice,
                &SystemClock,
            );
            if let Some(outcome) = Feedback::apply(
                &mut techniques.feedback,
                result,
                "Technique status updated.",
            ) {
                for warning in outcome.warnings {
                    techniques.feedback = Some(Feedback::warning(warning));
                }
            }
        }
        if ui.button("Record trial").clicked() {
            techniques.trial_dialog = Some(TrialDialog::new(technique.id));
        }
        if ui.button("Manage competencies").clicked() {
            open_link_dialog(techniques, services, technique.id);
        }
    });

    if let Some(procedure) = technique
        .procedure_md
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Procedure").strong());
        ui.label(procedure);
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Linked competencies").strong());
    if detail.competencies.is_empty() {
        ui.label(
            egui::RichText::new("No competencies linked.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for competency in &detail.competencies {
            ui.horizontal_wrapped(|ui| {
                ui.label(&competency.name);
                status_badge(
                    ui,
                    competency.status.label(),
                    competency.status.is_archived(),
                    tokens,
                );
            });
        }
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Trial history").strong());
    if detail.trials.is_empty() {
        ui.label(
            egui::RichText::new("No trials recorded yet.")
                .small()
                .color(tokens.text_muted),
        );
        return;
    }
    for trial in &detail.trials {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} · {}",
                format_date_utc(trial.trial_at_ms),
                trial.outcome.label()
            ));
        });
        if let Some(context) = &trial.context {
            ui.label(egui::RichText::new(context).small());
        }
        if let Some(notes) = &trial.notes {
            ui.label(egui::RichText::new(notes).small().color(tokens.text_muted));
        }
    }
}

const fn is_active(status: TechniqueStatus) -> bool {
    !matches!(status, TechniqueStatus::Rejected | TechniqueStatus::Retired)
}

fn open_link_dialog(
    techniques: &mut TechniquesUi,
    services: &ServiceContext<'_>,
    technique_id: EntityId,
) {
    let candidates = match competency_service::list_competencies(
        services.db(),
        crate::domain::competency::CompetencyFilter {
            status: crate::domain::enums::StatusFilter::All,
            ..Default::default()
        },
        crate::domain::competency::CompetencySort::Name,
    ) {
        Ok(values) => values
            .into_iter()
            .map(|value| Candidate {
                id: value.id,
                name: value.name,
                archived: value.status.is_archived(),
            })
            .collect(),
        Err(error) => {
            techniques.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    let selected = match technique_service::get_technique_detail(services.db(), technique_id) {
        Ok(detail) => detail
            .competencies
            .into_iter()
            .map(|value| value.id)
            .collect(),
        Err(error) => {
            techniques.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    techniques.link_dialog = Some(LinkDialog {
        technique_id,
        selected,
        candidates,
        error: None,
    });
}

fn render_technique_dialog(
    ctx: &egui::Context,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = techniques.dialog.as_mut() else {
        return;
    };
    let save_enabled = !dialog.name.trim().is_empty();
    let disabled_reason = (!save_enabled).then_some("Enter a name to save.");
    let accent = crate::domain::settings::RgbColor::default_accent();
    let has_details =
        !dialog.source_label.trim().is_empty() || !dialog.source_uri.trim().is_empty();

    let action = form_dialog(
        ctx,
        FormDialogConfig {
            id: "technique-dialog",
            title: dialog.title(),
            save_label: "Save technique",
            save_enabled,
            disabled_reason,
            accent,
            tokens,
        },
        |ui| {
            form_field(
                ui,
                "Name",
                true,
                None,
                dialog.error.as_deref(),
                tokens,
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.name)
                            .hint_text("Required")
                            .desired_width(f32::INFINITY),
                    )
                },
            );

            form_field(ui, "Description", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut dialog.description)
                        .hint_text("Optional")
                        .desired_width(f32::INFINITY)
                        .desired_rows(3),
                )
            });

            form_field(ui, "Steps", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut dialog.procedure_md)
                        .hint_text("Optional steps to follow")
                        .desired_width(f32::INFINITY)
                        .desired_rows(5),
                )
            });

            more_details(ui, "technique-more-details", has_details, |ui| {
                form_field(ui, "Source name", false, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.source_label)
                            .hint_text("Optional book, person, or course")
                            .desired_width(f32::INFINITY),
                    )
                });
                form_field(ui, "Source link", false, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.source_uri)
                            .hint_text("Optional web address")
                            .desired_width(f32::INFINITY),
                    )
                });
            });
        },
    );

    if action == FormDialogAction::Cancel {
        techniques.dialog = None;
        return;
    }
    if action != FormDialogAction::Save {
        return;
    }

    let Some(dialog) = techniques.dialog.take() else {
        return;
    };
    let saved = dialog.clone();
    let result = if let Some(id) = dialog.id {
        technique_service::update_technique(
            services.db(),
            id,
            UpdateTechnique {
                name: dialog.name,
                description: some_or_none(dialog.description),
                procedure_md: some_or_none(dialog.procedure_md),
                source_label: some_or_none(dialog.source_label),
                source_uri: some_or_none(dialog.source_uri),
            },
            &SystemClock,
        )
    } else {
        technique_service::create_technique(
            services.db(),
            NewTechnique {
                name: dialog.name,
                description: some_or_none(dialog.description),
                procedure_md: some_or_none(dialog.procedure_md),
                source_label: some_or_none(dialog.source_label),
                source_uri: some_or_none(dialog.source_uri),
            },
            &SystemClock,
        )
    };
    match result {
        Ok(technique) => {
            techniques.selected = Some(technique.id);
            techniques.status_choice = technique.status;
            techniques.feedback = Some(Feedback::success("Technique saved."));
        }
        Err(error) => {
            techniques.dialog = Some(TechniqueDialog {
                error: Some(Feedback::error(&error).message),
                ..without_error(&saved)
            });
        }
    }
}

fn without_error(dialog: &TechniqueDialog) -> TechniqueDialog {
    TechniqueDialog {
        error: None,
        ..dialog.clone()
    }
}

fn some_or_none(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

fn render_trial_dialog(
    ctx: &egui::Context,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = techniques.trial_dialog.as_mut() else {
        return;
    };
    let mut save = false;
    let mut cancel = false;
    egui::Window::new("Record technique trial")
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let date_label = ui.label("Trial date");
            ui.add(
                egui::TextEdit::singleline(&mut dialog.date_text)
                    .hint_text("YYYY-MM-DD")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(date_label.id);

            let outcome_label = ui.label("Outcome");
            egui::ComboBox::from_id_salt("trial_outcome")
                .selected_text(dialog.outcome.label())
                .show_ui(ui, |ui| {
                    for outcome in TechniqueTrialOutcome::ALL {
                        ui.selectable_value(&mut dialog.outcome, outcome, outcome.label());
                    }
                })
                .response
                .labelled_by(outcome_label.id);

            ui.add_space(6.0);
            let context_label = ui.label("Context");
            ui.add(
                egui::TextEdit::multiline(&mut dialog.context)
                    .hint_text("Optional situation in which it was tried")
                    .desired_width(f32::INFINITY)
                    .desired_rows(3),
            )
            .labelled_by(context_label.id);

            ui.add_space(6.0);
            let notes_label = ui.label("Notes");
            ui.add(
                egui::TextEdit::multiline(&mut dialog.notes)
                    .hint_text("Optional evaluation notes")
                    .desired_width(f32::INFINITY)
                    .desired_rows(3),
            )
            .labelled_by(notes_label.id);

            ui.checkbox(&mut dialog.allow_future, "Confirm a future trial date");
            if let Some(error) = &dialog.error {
                ui.label(egui::RichText::new(error).color(tokens.danger));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                save = ui.button("Save trial").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });

    if cancel {
        techniques.trial_dialog = None;
        return;
    }
    if !save {
        return;
    }

    let Some(dialog) = techniques.trial_dialog.clone() else {
        return;
    };
    let trial_at_ms = match dialog.trial_at_ms() {
        Ok(value) => value,
        Err(error) => {
            techniques.trial_dialog = Some(TrialDialog {
                error: Some(Feedback::error(&error).message),
                ..dialog
            });
            return;
        }
    };
    let result = technique_service::record_trial(
        services.db(),
        dialog.technique_id,
        NewTechniqueTrial {
            trial_at_ms,
            context: some_or_none(dialog.context.clone()),
            outcome: dialog.outcome,
            notes: some_or_none(dialog.notes.clone()),
            submission_id: None,
            allow_future: dialog.allow_future,
        },
        &SystemClock,
    );
    match result {
        Ok(outcome) => {
            techniques.trial_dialog = None;
            techniques.feedback = Some(Feedback::success("Trial recorded."));
            for warning in outcome.warnings {
                techniques.feedback = Some(Feedback::warning(warning));
            }
        }
        Err(error) => {
            techniques.trial_dialog = Some(TrialDialog {
                error: Some(Feedback::error(&error).message),
                ..dialog
            });
        }
    }
}

fn render_link_dialog(
    ctx: &egui::Context,
    techniques: &mut TechniquesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = techniques.link_dialog.as_mut() else {
        return;
    };
    let mut save = false;
    let mut cancel = false;
    egui::Window::new("Manage linked competencies")
        .collapsible(false)
        .resizable(false)
        .min_width(380.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if dialog.candidates.is_empty() {
                ui.label(
                    egui::RichText::new("Create a competency before linking it.")
                        .color(tokens.text_muted),
                );
            }
            for candidate in dialog.candidates.clone() {
                let mut selected = dialog.selected.contains(&candidate.id);
                let label = if candidate.archived {
                    format!("{} (Archived)", candidate.name)
                } else {
                    candidate.name.clone()
                };
                if ui.checkbox(&mut selected, label).clicked() {
                    if selected {
                        dialog.selected.insert(candidate.id);
                    } else {
                        dialog.selected.remove(&candidate.id);
                    }
                }
            }
            if let Some(error) = &dialog.error {
                ui.label(egui::RichText::new(error).color(tokens.danger));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                save = ui.button("Save links").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });

    if cancel {
        techniques.link_dialog = None;
        return;
    }
    if !save {
        return;
    }

    let Some(dialog) = techniques.link_dialog.take() else {
        return;
    };
    let ids: Vec<EntityId> = dialog.selected.into_iter().collect();
    Feedback::apply(
        &mut techniques.feedback,
        technique_service::set_competencies(services.db(), dialog.technique_id, &ids, &SystemClock),
        "Competency links updated.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_dialog_starts_blank_without_a_saved_identifier() {
        let dialog = TechniqueDialog::new();
        assert!(dialog.id.is_none());
        assert!(dialog.name.is_empty());
        assert_eq!(dialog.title(), "New technique");
    }

    #[test]
    fn trial_dialog_parses_iso_dates_and_rejects_other_text() {
        let mut dialog = TrialDialog::new(EntityId::from_u128(1));
        dialog.date_text = "2026-01-02".to_owned();
        assert_eq!(
            dialog.trial_at_ms().expect("date"),
            1_767_225_600_000 + 86_400_000
        );
        dialog.date_text = "tomorrow".to_owned();
        assert!(dialog.trial_at_ms().is_err());
    }

    #[test]
    fn optional_values_stay_absent() {
        assert!(some_or_none(String::new()).is_none());
        assert_eq!(some_or_none("note".to_owned()), Some("note".to_owned()));
    }

    #[test]
    fn default_state_has_no_selection_or_feedback() {
        let state = TechniquesUi::default();
        assert!(state.selected.is_none());
        assert!(state.dialog.is_none());
        assert!(state.filter.status.is_none());
        assert!(is_active(TechniqueStatus::Proposed));
        assert!(!is_active(TechniqueStatus::Retired));
    }
}

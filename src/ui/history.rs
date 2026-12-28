use crate::domain::ids::EntityId;
use crate::domain::review::ReviewDraft;
use crate::infrastructure::clock::SystemClock;
use crate::services::{ServiceContext, competency_service, progression_service, review_service};
use crate::ui::components::form::{
    FormDialogAction, FormDialogConfig, date_field, form_dialog, form_field,
};
use crate::ui::feedback::Feedback;
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone, Default)]
pub struct HistoryUi {
    pub show_review_form: bool,
    pub title: String,
    pub review_type: String,
    pub review_date: String,
    pub body_md: String,
    pub search: String,
    pub competency_filter: String,
    pub editing_review_id: Option<EntityId>,
    pub selected_review_id: Option<EntityId>,
    pub selected_competency_id: Option<EntityId>,
    pub feedback: Option<Feedback>,
}

pub fn render_history(
    ui: &mut egui::Ui,
    state: &mut HistoryUi,
    xp_enabled: bool,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let connection = services.db();
    ui.heading("History");
    ui.label(egui::RichText::new("Reviews and XP history.").color(tokens.text_muted));
    ui.add_space(8.0);
    if let Some(fb) = state.feedback.clone() {
        ui.colored_label(
            match fb.tone {
                crate::ui::feedback::FeedbackTone::Success => tokens.success,
                crate::ui::feedback::FeedbackTone::Error => tokens.danger,
            },
            fb.message,
        );
        ui.add_space(8.0);
    }
    if xp_enabled {
        let balance = progression_service::get_balance(connection).unwrap_or(0);
        ui.label(egui::RichText::new(format!("XP balance: {}", balance)).strong());
        ui.add_space(8.0);
    }

    ui.horizontal(|ui| {
        if ui.button("New review").clicked() {
            clear_review_form(state);
            state.show_review_form = true;
        }
    });

    if state.show_review_form {
        let modal_title = if state.editing_review_id.is_some() {
            "Edit review"
        } else {
            "New review"
        };
        let save_label = if state.editing_review_id.is_some() {
            "Save changes"
        } else {
            "Save review"
        };
        let save_enabled = !state.title.trim().is_empty() && !state.review_type.trim().is_empty();
        let disabled_reason = (!save_enabled).then_some("Enter a title and type to save.");
        if state.review_date.trim().is_empty() {
            state.review_date = chrono::Local::now().format("%Y-%m-%d").to_string();
        }
        let action = form_dialog(
            ui.ctx(),
            FormDialogConfig {
                id: "review-dialog",
                title: modal_title,
                save_label,
                save_enabled,
                disabled_reason,
                accent: crate::domain::settings::RgbColor::default_accent(),
                tokens,
            },
            |ui| {
                form_field(ui, "Title", true, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.title)
                            .hint_text("Review title")
                            .desired_width(f32::INFINITY),
                    )
                });
                form_field(ui, "Type", true, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut state.review_type)
                            .hint_text("weekly, monthly, ...")
                            .desired_width(f32::INFINITY),
                    )
                });
                date_field(ui, "Date", &mut state.review_date, None, None, tokens);
                form_field(ui, "Body", false, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.body_md)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text("What happened, what changed, what to do next"),
                    )
                });
            },
        );
        match action {
            FormDialogAction::Cancel => {
                clear_review_form(state);
                state.show_review_form = false;
            }
            FormDialogAction::Save => {
                let draft = ReviewDraft {
                    title: state.title.clone(),
                    review_type: state.review_type.clone(),
                    review_date: state.review_date.clone(),
                    body_md: state.body_md.clone(),
                };
                let result = if let Some(id) = state.editing_review_id {
                    review_service::update_review(connection, id, draft, &SystemClock).map(|_| ())
                } else {
                    review_service::create_review(connection, draft, &SystemClock).map(|_| ())
                };
                match result {
                    Ok(()) => {
                        state.feedback =
                            Some(Feedback::success(if state.editing_review_id.is_some() {
                                "Review updated."
                            } else {
                                "Review created."
                            }));
                        clear_review_form(state);
                        state.show_review_form = false;
                    }
                    Err(e) => state.feedback = Some(Feedback::error(&e)),
                }
            }
            FormDialogAction::None => {}
        }
    }

    ui.add_space(12.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Reviews").strong());
        let lbl = ui.label("Search");
        ui.add(egui::TextEdit::singleline(&mut state.search).hint_text("Filter reviews"))
            .labelled_by(lbl.id);
    });
    let mut reviews = review_service::list_reviews(connection).unwrap_or_default();
    let q = state.search.trim().to_lowercase();
    if !q.is_empty() {
        reviews.retain(|r| {
            r.title.to_lowercase().contains(&q)
                || r.review_type.to_lowercase().contains(&q)
                || r.review_date.to_lowercase().contains(&q)
                || r.body_md.to_lowercase().contains(&q)
        });
    }
    if reviews.is_empty() {
        ui.label(
            egui::RichText::new(if q.is_empty() {
                "No reviews yet."
            } else {
                "No reviews match this filter."
            })
            .color(tokens.text_muted),
        );
    } else {
        for r in &reviews {
            let selected = state.selected_review_id == Some(r.id);
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(selected, &r.title).clicked() {
                        state.selected_review_id = Some(r.id);
                    }
                    ui.label(
                        egui::RichText::new(format!("{} · {}", r.review_type, r.review_date))
                            .small()
                            .color(tokens.text_muted),
                    );
                });
                if !r.body_md.trim().is_empty() {
                    ui.label(&r.body_md);
                }
                let linked =
                    review_service::list_competency_ids(connection, r.id).unwrap_or_default();
                if !linked.is_empty() {
                    ui.label(
                        egui::RichText::new(format!("Linked competencies: {}", linked.len()))
                            .small()
                            .color(tokens.text_muted),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Edit").clicked() {
                        state.show_review_form = true;
                        state.editing_review_id = Some(r.id);
                        state.selected_review_id = Some(r.id);
                        state.title = r.title.clone();
                        state.review_type = r.review_type.clone();
                        state.review_date = r.review_date.clone();
                        state.body_md = r.body_md.clone();
                    }
                });
            });
            ui.add_space(4.0);
        }
    }

    if let Some(review_id) = state
        .selected_review_id
        .or_else(|| reviews.first().map(|r| r.id))
    {
        state.selected_review_id = Some(review_id);
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Selected review competencies").strong());
        let competencies = competency_service::list_competencies(
            connection,
            crate::domain::competency::CompetencyFilter::default(),
            crate::domain::competency::CompetencySort::Name,
        )
        .unwrap_or_default();
        let linked = review_service::list_competency_ids(connection, review_id).unwrap_or_default();
        if linked.is_empty() {
            ui.label(
                egui::RichText::new("No competencies linked.")
                    .small()
                    .color(tokens.text_muted),
            );
        } else {
            for id in &linked {
                let name = competencies
                    .iter()
                    .find(|c| c.id == *id)
                    .map(|c| c.name.as_str())
                    .unwrap_or("Unknown competency");
                ui.horizontal(|ui| {
                    ui.label(name);
                    if ui.small_button("Unlink").clicked()
                        && let Err(e) =
                            review_service::unlink_competency(connection, review_id, *id)
                    {
                        state.feedback = Some(Feedback::error(&e));
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            let lbl = ui.label("Find competency");
            ui.add(
                egui::TextEdit::singleline(&mut state.competency_filter)
                    .hint_text("Filter competencies"),
            )
            .labelled_by(lbl.id);
            egui::ComboBox::from_id_salt("review-link-competency")
                .selected_text(
                    state
                        .selected_competency_id
                        .and_then(|id| competencies.iter().find(|c| c.id == id))
                        .map(|c| c.name.as_str())
                        .unwrap_or("Select competency"),
                )
                .show_ui(ui, |ui| {
                    let q = state.competency_filter.trim().to_lowercase();
                    for c in competencies
                        .iter()
                        .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
                    {
                        ui.selectable_value(&mut state.selected_competency_id, Some(c.id), &c.name);
                    }
                });
            if ui.button("Link competency").clicked()
                && let Some(id) = state.selected_competency_id
            {
                match review_service::link_competency(connection, review_id, id, &SystemClock) {
                    Ok(()) => {
                        state.feedback = Some(Feedback::success("Competency linked to review."))
                    }
                    Err(e) => state.feedback = Some(Feedback::error(&e)),
                }
            }
        });
    }

    if xp_enabled {
        ui.add_space(12.0);
        ui.separator();
        ui.label(egui::RichText::new("Recent XP events").strong());
        let events = progression_service::list_recent_events(connection, 20).unwrap_or_default();
        if events.is_empty() {
            ui.label(egui::RichText::new("No XP events yet.").color(tokens.text_muted));
        } else {
            for e in events {
                let status = if e.is_voided { " (voided)" } else { "" };
                ui.label(format!(
                    "{} pts · {}{} · {}",
                    e.points, e.description, status, e.event_type
                ));
            }
        }
    }
}

fn clear_review_form(state: &mut HistoryUi) {
    state.title.clear();
    state.review_type.clear();
    state.review_date.clear();
    state.body_md.clear();
    state.editing_review_id = None;
}

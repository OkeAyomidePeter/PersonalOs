use std::collections::BTreeMap;

use crate::domain::competency::{CompetencyFilter, CompetencySort};
use crate::domain::engagement::{
    EngagementFactor, EngagementSession, EngagementStatus, FactorFeedback, SessionFactorDraft,
    StartSessionDraft,
};
use crate::domain::ids::EntityId;
use crate::domain::settings::RgbColor;
use crate::errors::to_user_message;
use crate::infrastructure::clock::{Clock, SystemClock};
use crate::services::{ServiceContext, competency_service, engagement_service, objective_service};
use crate::ui::components::buttons::{danger_button, primary_button, secondary_button};
use crate::ui::components::cards::{page_header, section_panel};
use crate::ui::components::empty_state::empty_state_panel;
use crate::ui::components::status_badge::{BadgeTone, badge};
use crate::ui::feedback::{Feedback, render_feedback};
use crate::ui::icons::Icon;
use crate::ui::theme::{Radii, Spacing, ThemeTokens, Typography, to_color32};

#[derive(Debug, Clone, Default)]
pub struct EngagementUi {
    pub task_label: String,
    pub planned_minutes: String,
    pub selected_objective_id: Option<EntityId>,
    pub selected_competency_id: Option<EntityId>,
    pub selected_factors: [bool; 5],
    pub interventions: [String; 5],
    pub outcome_notes: String,
    pub helpfulness: BTreeMap<EngagementFactor, Option<u8>>,
    pub feedback: Option<Feedback>,
}

impl EngagementUi {
    fn clear_start_form(&mut self) {
        self.task_label.clear();
        self.planned_minutes.clear();
        self.selected_objective_id = None;
        self.selected_competency_id = None;
        self.selected_factors = [false; 5];
        self.interventions = Default::default();
    }

    fn clear_finish_form(&mut self) {
        self.outcome_notes.clear();
        self.helpfulness.clear();
    }
}

pub fn render_engagement(
    ui: &mut egui::Ui,
    state: &mut EngagementUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let accent = RgbColor::default_accent();
    page_header(
        ui,
        "Engagement — IN-CUP",
        "Design task conditions using Interest, Novelty, Challenge, Urgency, and Passion. Observational, not clinical.",
        tokens,
        |_| {},
    );

    render_feedback(ui, &mut state.feedback, tokens);

    let active = engagement_service::get_active_session(services.db()).unwrap_or(None);
    if let Some(session) = active {
        render_active_session(ui, state, &session, services, accent, tokens);
    } else {
        render_start_form(ui, state, services, accent, tokens);
    }

    ui.add_space(Spacing::LG);
    render_factor_stats(ui, services, tokens);
    ui.add_space(Spacing::MD);
    render_session_history(ui, services, tokens);
}

fn render_active_session(
    ui: &mut egui::Ui,
    state: &mut EngagementUi,
    session: &EngagementSession,
    services: &mut ServiceContext<'_>,
    accent: RgbColor,
    tokens: ThemeTokens,
) {
    let now_ms = SystemClock.now_ms();
    let (elapsed, _) = session.elapsed_seconds(now_ms);
    let accent_c = to_color32(accent);

    egui::Frame::new()
        .fill(tokens.surface)
        .corner_radius(egui::CornerRadius::same(Radii::LG))
        .stroke(egui::Stroke::new(1.5, accent_c))
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                badge(ui, "Active Session", BadgeTone::Accent, accent_c, tokens);
                ui.add_space(Spacing::SM);
                ui.label(Typography::section_heading(&session.task_label, tokens));
            });

            ui.add_space(Spacing::MD);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("Elapsed: {}", format_duration(elapsed)))
                        .font(egui::FontId::monospace(24.0))
                        .strong()
                        .color(tokens.text_primary),
                );
                if let Some(rem) = session.remaining_seconds(now_ms) {
                    ui.label(Typography::muted("·", tokens));
                    let text = if rem >= 0 {
                        format!("Remaining: {}", format_duration(rem))
                    } else {
                        format!("Exceeded planned block by: {}", format_duration(-rem))
                    };
                    ui.label(Typography::mono(text, tokens));
                }
            });

            if !session.factors.is_empty() {
                ui.add_space(Spacing::MD);
                ui.separator();
                ui.add_space(Spacing::SM);
                ui.label(Typography::card_title(
                    "Selected IN-CUP adjustments",
                    tokens,
                ));
                ui.add_space(Spacing::XS);

                for f in &session.factors {
                    egui::Frame::new()
                        .fill(tokens.surface_raised)
                        .corner_radius(egui::CornerRadius::same(Radii::SM))
                        .stroke(egui::Stroke::new(1.0, tokens.border_subtle))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(Typography::card_title(f.factor.label(), tokens));
                            if let Some(note) = &f.intervention {
                                ui.label(Typography::muted(note, tokens));
                            }
                            let current_rating = state.helpfulness.entry(f.factor).or_insert(None);
                            ui.horizontal(|ui| {
                                ui.label(Typography::caption("Helpfulness (optional):", tokens));
                                if ui
                                    .selectable_label(current_rating.is_none(), "Unrated")
                                    .clicked()
                                {
                                    *current_rating = None;
                                }
                                for rating in 1..=5u8 {
                                    if ui
                                        .selectable_label(
                                            *current_rating == Some(rating),
                                            rating.to_string(),
                                        )
                                        .clicked()
                                    {
                                        *current_rating = Some(rating);
                                    }
                                }
                            });
                        });
                    ui.add_space(Spacing::XS);
                }
            }

            ui.add_space(Spacing::MD);
            let notes_lbl = ui.label("Outcome notes");
            ui.add(
                egui::TextEdit::multiline(&mut state.outcome_notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Optional reflection on how the session went"),
            )
            .labelled_by(notes_lbl.id);

            ui.add_space(Spacing::MD);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Complete session", accent).clicked() {
                    finish_active(state, session, EngagementStatus::Completed, services);
                }
                if secondary_button(ui, "Mark partial", tokens).clicked() {
                    finish_active(state, session, EngagementStatus::Partial, services);
                }
                if danger_button(ui, "Interrupt session", tokens).clicked() {
                    finish_active(state, session, EngagementStatus::Interrupted, services);
                }
            });
        });
}

fn finish_active(
    state: &mut EngagementUi,
    session: &EngagementSession,
    outcome: EngagementStatus,
    services: &mut ServiceContext<'_>,
) {
    let feedback: Vec<FactorFeedback> = session
        .factors
        .iter()
        .map(|f| FactorFeedback {
            factor: f.factor,
            helpfulness: state.helpfulness.get(&f.factor).copied().flatten(),
        })
        .collect();
    let notes = Some(state.outcome_notes.as_str()).filter(|s| !s.trim().is_empty());
    match engagement_service::finish_session(
        services.db(),
        session.id,
        outcome,
        notes,
        &feedback,
        &SystemClock,
    ) {
        Ok(out) => {
            state.clear_finish_form();
            let msg = if out.warnings.is_empty() {
                format!("Session marked {}.", outcome.label())
            } else {
                format!(
                    "Session marked {}. {}",
                    outcome.label(),
                    out.warnings.join(" ")
                )
            };
            state.feedback = Some(Feedback::success(msg));
        }
        Err(err) => {
            state.feedback = Some(Feedback::error(&err));
        }
    }
}

fn render_start_form(
    ui: &mut egui::Ui,
    state: &mut EngagementUi,
    services: &mut ServiceContext<'_>,
    accent: RgbColor,
    tokens: ThemeTokens,
) {
    section_panel(ui, tokens, |ui| {
        ui.label(Typography::section_heading("Start a focus session", tokens));
        ui.add_space(Spacing::SM);

        ui.horizontal(|ui| {
            let lbl = ui.label("Task label");
            ui.add(
                egui::TextEdit::singleline(&mut state.task_label)
                    .hint_text("What are you working on?")
                    .desired_width(340.0),
            )
            .labelled_by(lbl.id);
        });
        ui.horizontal(|ui| {
            let lbl = ui.label("Planned duration (minutes)");
            ui.add(
                egui::TextEdit::singleline(&mut state.planned_minutes)
                    .hint_text("Optional (1-1440)")
                    .desired_width(140.0),
            )
            .labelled_by(lbl.id);
        });

        let objectives = objective_service::list_objectives(services.db()).unwrap_or_default();
        let competencies = competency_service::list_competencies(
            services.db(),
            CompetencyFilter::default(),
            CompetencySort::Name,
        )
        .unwrap_or_default();

        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("engagement-objective")
                .selected_text(
                    state
                        .selected_objective_id
                        .and_then(|id| objectives.iter().find(|o| o.id == id))
                        .map(|o| o.title.as_str())
                        .unwrap_or("Optional objective"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.selected_objective_id, None, "None");
                    for o in &objectives {
                        ui.selectable_value(&mut state.selected_objective_id, Some(o.id), &o.title);
                    }
                });

            egui::ComboBox::from_id_salt("engagement-competency")
                .selected_text(
                    state
                        .selected_competency_id
                        .and_then(|id| competencies.iter().find(|c| c.id == id))
                        .map(|c| c.name.as_str())
                        .unwrap_or("Optional competency"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.selected_competency_id, None, "None");
                    for c in &competencies {
                        ui.selectable_value(&mut state.selected_competency_id, Some(c.id), &c.name);
                    }
                });
        });

        ui.add_space(Spacing::MD);
        ui.label(Typography::card_title(
            "Select IN-CUP factors to activate engagement (optional)",
            tokens,
        ));
        ui.add_space(Spacing::XS);

        for (idx, factor) in EngagementFactor::ALL.iter().enumerate() {
            egui::Frame::new()
                .fill(tokens.surface_raised)
                .corner_radius(egui::CornerRadius::same(Radii::SM))
                .stroke(egui::Stroke::new(
                    1.0,
                    if state.selected_factors[idx] {
                        to_color32(accent)
                    } else {
                        tokens.border_subtle
                    },
                ))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.checkbox(&mut state.selected_factors[idx], factor.label());
                    ui.label(Typography::caption(factor.description(), tokens));
                    if state.selected_factors[idx] {
                        ui.add_space(Spacing::XS);
                        ui.add(
                            egui::TextEdit::singleline(&mut state.interventions[idx])
                                .desired_width(f32::INFINITY)
                                .hint_text("Optional adjustment for this factor"),
                        );
                    }
                });
            ui.add_space(Spacing::XS);
        }

        ui.add_space(Spacing::SM);
        if primary_button(ui, "Start session", accent).clicked() {
            let planned_duration_minutes = if state.planned_minutes.trim().is_empty() {
                None
            } else {
                match state.planned_minutes.trim().parse::<u16>() {
                    Ok(m) => Some(m),
                    Err(_) => {
                        state.feedback = Some(Feedback::warning(
                            "Planned duration must be a whole number of minutes (1-1440).",
                        ));
                        return;
                    }
                }
            };

            let mut factors = Vec::new();
            for (idx, factor) in EngagementFactor::ALL.iter().enumerate() {
                if state.selected_factors[idx] {
                    let note = state.interventions[idx].trim();
                    factors.push(SessionFactorDraft {
                        factor: *factor,
                        intervention: (!note.is_empty()).then(|| note.to_owned()),
                    });
                }
            }

            match engagement_service::start_session(
                services.db(),
                StartSessionDraft {
                    task_label: state.task_label.clone(),
                    objective_id: state.selected_objective_id,
                    competency_id: state.selected_competency_id,
                    planned_duration_minutes,
                    factors,
                },
                &SystemClock,
            ) {
                Ok(_) => {
                    state.clear_start_form();
                    state.feedback = Some(Feedback::success("Engagement session started."));
                }
                Err(err) => {
                    state.feedback = Some(Feedback::warning(to_user_message(&err).detail));
                }
            }
        }
    });
}

fn render_factor_stats(ui: &mut egui::Ui, services: &ServiceContext<'_>, tokens: ThemeTokens) {
    section_panel(ui, tokens, |ui| {
        ui.label(Typography::section_heading("Factor observations", tokens));
        ui.add_space(Spacing::XS);
        let stats = engagement_service::factor_statistics(services.db(), 3).unwrap_or_default();
        for s in stats {
            let avg_text = match s.average_helpfulness {
                Some(avg) => format!("avg {avg:.1}/5 ({} rated)", s.rated_count),
                None => format!("{} rated (avg shown at 3+)", s.rated_count),
            };
            ui.horizontal(|ui| {
                ui.label(s.factor.label());
                ui.label(Typography::caption(
                    format!("{} selected · {}", s.selected_count, avg_text),
                    tokens,
                ));
            });
        }
    });
}

fn render_session_history(ui: &mut egui::Ui, services: &ServiceContext<'_>, tokens: ThemeTokens) {
    let sessions =
        engagement_service::list_sessions(services.db(), None, 20, 0).unwrap_or_default();
    if sessions.is_empty() {
        empty_state_panel(
            ui,
            Icon::Engagement,
            "No engagement sessions yet",
            "Start a session above to observe which IN-CUP conditions help you engage.",
            None,
            RgbColor::default_accent(),
            tokens,
        );
        return;
    }

    section_panel(ui, tokens, |ui| {
        ui.label(Typography::section_heading("Recent sessions", tokens));
        ui.add_space(Spacing::XS);
        for s in sessions {
            let duration = s
                .actual_duration_seconds
                .map(format_duration)
                .unwrap_or_else(|| "in progress".to_owned());
            let tone = match s.status {
                EngagementStatus::Completed => BadgeTone::Success,
                EngagementStatus::Partial => BadgeTone::Warning,
                EngagementStatus::Interrupted => BadgeTone::Danger,
                EngagementStatus::Active => BadgeTone::Accent,
            };
            ui.horizontal(|ui| {
                badge(
                    ui,
                    s.status.label(),
                    tone,
                    to_color32(RgbColor::default_accent()),
                    tokens,
                );
                ui.label(&s.task_label);
                if let Some(obj_id) = s.objective_id
                    && let Ok(obj) =
                        crate::services::objective_service::get_objective(services.db(), obj_id)
                {
                    ui.label(
                        egui::RichText::new(format!("· Objective: {}", obj.title))
                            .small()
                            .color(tokens.text_muted),
                    );
                }
                if let Some(comp_id) = s.competency_id
                    && let Ok(comp) = crate::services::competency_service::get_competency_detail(
                        services.db(),
                        comp_id,
                    )
                {
                    ui.label(
                        egui::RichText::new(format!("· Skill: {}", comp.competency.name))
                            .small()
                            .color(tokens.text_muted),
                    );
                }
                ui.label(Typography::mono(duration, tokens));
            });
        }
    });
}

fn format_duration(seconds: i64) -> String {
    let s = seconds.max(0);
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    let secs = s % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

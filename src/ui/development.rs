use crate::domain::evidence::{EvidenceType, NewEvidence, UpdateEvidence};
use crate::domain::ids::EntityId;
use crate::domain::objective::{ObjectiveDraft, ObjectiveStatus};
use crate::domain::project::{ProjectDraft, ProjectStatus};
use crate::infrastructure::clock::SystemClock;
use crate::services::{
    ServiceContext, assessment_service, competency_service, evidence_service, knowledge_service,
    objective_service, project_service,
};
use crate::ui::capabilities::EvidenceDraftUi;
use crate::ui::components::form::{
    ChoiceFieldConfig, FormDialogAction, FormDialogConfig, choice_field, date_field, form_dialog,
    form_field, more_details,
};
use crate::ui::feedback::{Feedback, format_date_utc};
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevelopmentTab {
    #[default]
    Projects,
    Objectives,
    Assessments,
    Evidence,
}

impl DevelopmentTab {
    pub const ALL: [Self; 4] = [
        Self::Projects,
        Self::Objectives,
        Self::Assessments,
        Self::Evidence,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Projects => "Projects",
            Self::Objectives => "Objectives",
            Self::Assessments => "Assessments",
            Self::Evidence => "Evidence",
        }
    }
}
#[derive(Debug, Clone)]
pub struct ProjectDraftUi {
    pub id: Option<EntityId>,
    pub title: String,
    pub description: String,
    pub status: ProjectStatus,
    pub start_date: String,
    pub target_date: String,
    pub notes_md: String,
}

impl Default for ProjectDraftUi {
    fn default() -> Self {
        Self {
            id: None,
            title: String::new(),
            description: String::new(),
            status: ProjectStatus::Active,
            start_date: String::new(),
            target_date: String::new(),
            notes_md: String::new(),
        }
    }
}

impl ProjectDraftUi {
    fn to_draft(&self) -> ProjectDraft {
        ProjectDraft {
            title: self.title.clone(),
            description: Some(self.description.clone()).filter(|s| !s.trim().is_empty()),
            status: self.status,
            start_date: Some(self.start_date.clone()).filter(|s| !s.trim().is_empty()),
            target_date: Some(self.target_date.clone()).filter(|s| !s.trim().is_empty()),
            notes_md: Some(self.notes_md.clone()).filter(|s| !s.trim().is_empty()),
        }
    }
    fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone)]
pub struct ObjectiveDraftUi {
    pub id: Option<EntityId>,
    pub title: String,
    pub description: String,
    pub status: ObjectiveStatus,
    pub start_date: String,
    pub target_date: String,
}

impl Default for ObjectiveDraftUi {
    fn default() -> Self {
        Self {
            id: None,
            title: String::new(),
            description: String::new(),
            status: ObjectiveStatus::Active,
            start_date: String::new(),
            target_date: String::new(),
        }
    }
}

impl ObjectiveDraftUi {
    fn to_draft(&self) -> ObjectiveDraft {
        ObjectiveDraft {
            title: self.title.clone(),
            description: Some(self.description.clone()).filter(|s| !s.trim().is_empty()),
            status: self.status,
            start_date: Some(self.start_date.clone()).filter(|s| !s.trim().is_empty()),
            target_date: Some(self.target_date.clone()).filter(|s| !s.trim().is_empty()),
        }
    }
    fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Default)]
pub struct DevelopmentUi {
    pub tab: DevelopmentTab,
    pub project: ProjectDraftUi,
    pub objective: ObjectiveDraftUi,
    pub evidence: EvidenceDraftUi,
    pub show_evidence_form: bool,
    pub selected_project_id: Option<EntityId>,
    pub selected_objective_id: Option<EntityId>,
    pub selected_project_competency: Option<EntityId>,
    pub selected_project_knowledge: Option<EntityId>,
    pub selected_objective_competency: Option<EntityId>,
    pub project_search: String,
    pub objective_search: String,
    pub project_comp_filter: String,
    pub project_knowledge_filter: String,
    pub objective_comp_filter: String,
    pub pending_competency_jump: Option<EntityId>,
    pub feedback: Option<Feedback>,
    pub show_project_form: bool,
    pub show_objective_form: bool,
}

pub fn render_development(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.heading("Development");
    ui.label(
        egui::RichText::new("Projects, objectives, assessments, and evidence.")
            .color(tokens.text_muted),
    );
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

    ui.horizontal_wrapped(|ui| {
        for tab in DevelopmentTab::ALL {
            ui.selectable_value(&mut state.tab, tab, tab.label());
        }
    });
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);

    match state.tab {
        DevelopmentTab::Projects => render_projects_tab(ui, state, services, tokens),
        DevelopmentTab::Objectives => render_objectives_tab(ui, state, services, tokens),
        DevelopmentTab::Assessments => render_assessments_overview_tab(ui, state, services, tokens),
        DevelopmentTab::Evidence => render_evidence_overview_tab(ui, state, services, tokens),
    }
}

fn render_projects_tab(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Projects").strong());
        if ui
            .button(if state.show_project_form {
                "Hide project form"
            } else {
                "New project"
            })
            .clicked()
        {
            state.show_project_form = !state.show_project_form;
            if !state.show_project_form {
                state.project.clear();
            }
        }
    });
    ui.horizontal(|ui| {
        let lbl = ui.label("Search projects");
        ui.add(egui::TextEdit::singleline(&mut state.project_search).hint_text("Filter projects"))
            .labelled_by(lbl.id);
    });
    if state.show_project_form {
        render_project_form(ui.ctx(), state, services, tokens);
    }

    let mut projects = project_service::list_projects(services.db()).unwrap_or_default();
    let pq = state.project_search.trim().to_lowercase();
    if !pq.is_empty() {
        projects.retain(|p| {
            p.title.to_lowercase().contains(&pq)
                || p.description
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&pq)
                || p.status.label().to_lowercase().contains(&pq)
        });
    }
    if projects.is_empty() {
        ui.label(
            egui::RichText::new(if pq.is_empty() {
                "No projects yet."
            } else {
                "No projects match this filter."
            })
            .color(tokens.text_muted),
        );
    } else {
        for p in &projects {
            let selected = state.selected_project_id == Some(p.id);
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(selected, &p.title).clicked() {
                        state.selected_project_id = Some(p.id);
                    }
                    ui.label(
                        egui::RichText::new(format!("({})", p.status.label()))
                            .small()
                            .color(tokens.text_muted),
                    );
                });
                if let Some(desc) = &p.description {
                    ui.label(desc);
                }
                let dates = match (&p.start_date, &p.target_date) {
                    (Some(s), Some(t)) => Some(format!("{s} -> {t}")),
                    (Some(s), None) => Some(format!("From {s}")),
                    (None, Some(t)) => Some(format!("Target {t}")),
                    (None, None) => None,
                };
                if let Some(dates) = dates {
                    ui.label(egui::RichText::new(dates).small().color(tokens.text_muted));
                }
                ui.horizontal_wrapped(|ui| {
                    if !p.status.is_archived() && ui.button("Edit").clicked() {
                        state.show_project_form = true;
                        state.project = ProjectDraftUi {
                            id: Some(p.id),
                            title: p.title.clone(),
                            description: p.description.clone().unwrap_or_default(),
                            status: p.status,
                            start_date: p.start_date.clone().unwrap_or_default(),
                            target_date: p.target_date.clone().unwrap_or_default(),
                            notes_md: p.notes_md.clone().unwrap_or_default(),
                        };
                    }
                    if !p.status.is_completed()
                        && !p.status.is_archived()
                        && ui.button("Complete").clicked()
                    {
                        match project_service::complete_project(services.db(), p.id, &SystemClock) {
                            Ok(_) => state.feedback = Some(Feedback::success("Project completed.")),
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                    if !p.status.is_archived() && ui.button("Archive").clicked() {
                        match project_service::archive_project(services.db(), p.id, &SystemClock) {
                            Ok(_) => state.feedback = Some(Feedback::success("Project archived.")),
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                    if p.status.is_archived() && ui.button("Restore").clicked() {
                        match project_service::restore_project(services.db(), p.id, &SystemClock) {
                            Ok(_) => state.feedback = Some(Feedback::success("Project restored.")),
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                });
            });
            ui.add_space(4.0);
        }
    }

    if let Some(project_id) = state
        .selected_project_id
        .or_else(|| projects.first().map(|p| p.id))
    {
        state.selected_project_id = Some(project_id);
        render_project_links(ui, state, services, project_id, tokens);
    }
}

fn render_objectives_tab(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Objectives").strong());
        if ui
            .button(if state.show_objective_form {
                "Hide objective form"
            } else {
                "New objective"
            })
            .clicked()
        {
            state.show_objective_form = !state.show_objective_form;
            if !state.show_objective_form {
                state.objective.clear();
            }
        }
    });
    ui.horizontal(|ui| {
        let lbl = ui.label("Search objectives");
        ui.add(
            egui::TextEdit::singleline(&mut state.objective_search).hint_text("Filter objectives"),
        )
        .labelled_by(lbl.id);
    });
    if state.show_objective_form {
        render_objective_form(ui.ctx(), state, services, tokens);
    }
    let mut objectives = objective_service::list_objectives(services.db()).unwrap_or_default();
    let oq = state.objective_search.trim().to_lowercase();
    if !oq.is_empty() {
        objectives.retain(|o| {
            o.title.to_lowercase().contains(&oq)
                || o.description
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&oq)
                || o.status.label().to_lowercase().contains(&oq)
        });
    }
    if objectives.is_empty() {
        ui.label(
            egui::RichText::new(if oq.is_empty() {
                "No objectives yet."
            } else {
                "No objectives match this filter."
            })
            .color(tokens.text_muted),
        );
    } else {
        for o in &objectives {
            let selected = state.selected_objective_id == Some(o.id);
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(selected, &o.title).clicked() {
                        state.selected_objective_id = Some(o.id);
                    }
                    ui.label(
                        egui::RichText::new(format!("({})", o.status.label()))
                            .small()
                            .color(tokens.text_muted),
                    );
                });
                if let Some(desc) = &o.description {
                    ui.label(desc);
                }
                ui.horizontal_wrapped(|ui| {
                    if !o.status.is_archived() && ui.button("Edit").clicked() {
                        state.show_objective_form = true;
                        state.objective = ObjectiveDraftUi {
                            id: Some(o.id),
                            title: o.title.clone(),
                            description: o.description.clone().unwrap_or_default(),
                            status: o.status,
                            start_date: o.start_date.clone().unwrap_or_default(),
                            target_date: o.target_date.clone().unwrap_or_default(),
                        };
                    }
                    if !o.status.is_completed()
                        && !o.status.is_archived()
                        && ui.button("Complete").clicked()
                    {
                        match objective_service::complete_objective(
                            services.db(),
                            o.id,
                            &SystemClock,
                        ) {
                            Ok(_) => {
                                state.feedback = Some(Feedback::success("Objective completed."))
                            }
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                    if !o.status.is_archived() && ui.button("Archive").clicked() {
                        match objective_service::archive_objective(
                            services.db(),
                            o.id,
                            &SystemClock,
                        ) {
                            Ok(_) => {
                                state.feedback = Some(Feedback::success("Objective archived."))
                            }
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                    if o.status.is_archived() && ui.button("Restore").clicked() {
                        match objective_service::restore_objective(
                            services.db(),
                            o.id,
                            &SystemClock,
                        ) {
                            Ok(_) => {
                                state.feedback = Some(Feedback::success("Objective restored."))
                            }
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                });
            });
            ui.add_space(4.0);
        }
    }
    if let Some(objective_id) = state
        .selected_objective_id
        .or_else(|| objectives.first().map(|o| o.id))
    {
        state.selected_objective_id = Some(objective_id);
        render_objective_links(ui, state, services, objective_id, tokens);
    }
}

fn render_assessments_overview_tab(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.label(
        egui::RichText::new(
            "All assessments across competencies. Select an entry to open that competency's assessment tools.",
        )
        .color(tokens.text_muted),
    );
    ui.add_space(8.0);

    let items = assessment_service::list_all_assessments(services.db(), true).unwrap_or_default();
    if items.is_empty() {
        ui.label(
            egui::RichText::new(
                "No assessments recorded yet. Open a competency under Capabilities to record an initial estimate or demonstrated assessment.",
            )
            .color(tokens.text_muted),
        );
        return;
    }

    for (comp_name, assessment) in items {
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(false, &comp_name).clicked() {
                    state.pending_competency_jump = Some(assessment.competency_id);
                }
                ui.label(
                    egui::RichText::new(format!(
                        "{} · level {} · {}",
                        assessment.kind.label(),
                        assessment.level_awarded.get(),
                        format_date_utc(assessment.assessed_at_ms)
                    ))
                    .small()
                    .color(tokens.text_muted),
                );
                if assessment.is_voided {
                    ui.label(egui::RichText::new("Voided").small().color(tokens.warning));
                }
            });
            ui.label(format!("Type: {}", assessment.assessment_type));
            if let Some(summary) = &assessment.summary {
                ui.label(
                    egui::RichText::new(summary)
                        .small()
                        .color(tokens.text_muted),
                );
            }
        });
        ui.add_space(4.0);
    }
}

fn render_evidence_overview_tab(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Evidence records").strong());
        if ui
            .button(if state.show_evidence_form {
                "Hide evidence form"
            } else {
                "New evidence"
            })
            .clicked()
        {
            state.show_evidence_form = !state.show_evidence_form;
            if !state.show_evidence_form {
                state.evidence = EvidenceDraftUi::default();
            }
        }
    });

    if state.show_evidence_form {
        ui.group(|ui| {
            ui.label(
                egui::RichText::new(if state.evidence.editing_id.is_some() {
                    "Edit evidence"
                } else {
                    "New evidence"
                })
                .strong(),
            );
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut state.evidence.title).hint_text("Required"))
                    .labelled_by(lbl.id);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Type");
                for t in EvidenceType::ALL {
                    ui.selectable_value(&mut state.evidence.evidence_type, t, t.label());
                }
            });
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label("Description");
                ui.add(
                    egui::TextEdit::singleline(&mut state.evidence.description)
                        .hint_text("Optional description"),
                )
                .labelled_by(lbl.id);
            });
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label("Source URI");
                ui.add(
                    egui::TextEdit::singleline(&mut state.evidence.external_uri)
                        .hint_text("Optional https://..."),
                )
                .labelled_by(lbl.id);
            });
            ui.horizontal_wrapped(|ui| {
                let lbl = ui.label("Local file");
                ui.add(
                    egui::TextEdit::singleline(&mut state.evidence.local_file_path)
                        .hint_text("Optional local file path"),
                )
                .labelled_by(lbl.id);
            });
            let txt_lbl = ui.label("Text content");
            ui.add(
                egui::TextEdit::multiline(&mut state.evidence.text_content)
                    .desired_rows(2)
                    .hint_text("Optional text excerpt"),
            )
            .labelled_by(txt_lbl.id);

            ui.horizontal(|ui| {
                if ui.button("Save evidence").clicked() {
                    let d = &state.evidence;
                    let result = if let Some(id) = d.editing_id {
                        evidence_service::update_evidence(
                            services.db(),
                            id,
                            UpdateEvidence {
                                title: d.title.clone(),
                                evidence_type: d.evidence_type,
                                description: Some(d.description.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                text_content: Some(d.text_content.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                external_uri: Some(d.external_uri.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                local_file_path: Some(d.local_file_path.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                captured_at_ms: None,
                            },
                            &SystemClock,
                        )
                    } else {
                        evidence_service::create_evidence(
                            services.db(),
                            NewEvidence {
                                title: d.title.clone(),
                                evidence_type: d.evidence_type,
                                description: Some(d.description.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                text_content: Some(d.text_content.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                external_uri: Some(d.external_uri.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                local_file_path: Some(d.local_file_path.clone())
                                    .filter(|s| !s.trim().is_empty()),
                                captured_at_ms: None,
                            },
                            &SystemClock,
                        )
                    };
                    match result {
                        Ok(out) => {
                            let mut msg = "Evidence saved.".to_owned();
                            if let Some(w) = out.warnings.first() {
                                msg.push(' ');
                                msg.push_str(w);
                            }
                            state.feedback = Some(Feedback::success(msg));
                            state.evidence = EvidenceDraftUi::default();
                            state.show_evidence_form = false;
                        }
                        Err(e) => state.feedback = Some(Feedback::error(&e)),
                    }
                }
                if ui.button("Cancel").clicked() {
                    state.evidence = EvidenceDraftUi::default();
                    state.show_evidence_form = false;
                }
            });
        });
        ui.add_space(6.0);
    }

    let items = evidence_service::list_evidence(services.db()).unwrap_or_default();
    if items.is_empty() {
        ui.label(egui::RichText::new("No evidence records yet.").color(tokens.text_muted));
        return;
    }

    for ev in items {
        let linked =
            evidence_service::list_linked_assessment_ids(services.db(), ev.id).unwrap_or_default();
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&ev.title).strong());
                ui.label(
                    egui::RichText::new(format!(
                        "{} · linked to {} assessment(s)",
                        ev.evidence_type.label(),
                        linked.len()
                    ))
                    .small()
                    .color(tokens.text_muted),
                );
            });
            if let Some(desc) = &ev.description {
                ui.label(desc);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Edit").clicked() {
                    state.show_evidence_form = true;
                    state.evidence = EvidenceDraftUi {
                        editing_id: Some(ev.id),
                        title: ev.title.clone(),
                        evidence_type: ev.evidence_type,
                        description: ev.description.clone().unwrap_or_default(),
                        text_content: ev.text_content.clone().unwrap_or_default(),
                        external_uri: ev.external_uri.clone().unwrap_or_default(),
                        local_file_path: ev.local_file_path.clone().unwrap_or_default(),
                    };
                }
                if linked.is_empty() {
                    if ui.button("Delete").clicked() {
                        match evidence_service::delete_evidence(services.db(), ev.id) {
                            Ok(()) => {
                                state.feedback = Some(Feedback::success("Evidence deleted."));
                            }
                            Err(e) => state.feedback = Some(Feedback::error(&e)),
                        }
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Linked to assessments — unlink before deleting")
                            .small()
                            .color(tokens.text_muted),
                    );
                }
            });
        });
        ui.add_space(4.0);
    }
}

fn render_project_form(
    ctx: &egui::Context,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let title = if state.project.id.is_some() {
        "Edit project"
    } else {
        "New project"
    };
    let save_label = if state.project.id.is_some() {
        "Save project"
    } else {
        "Create project"
    };
    let save_enabled = !state.project.title.trim().is_empty();
    let disabled_reason = (!save_enabled).then_some("Enter a title to save.");
    let has_details = state.project.status != ProjectStatus::Active
        || !state.project.start_date.trim().is_empty()
        || !state.project.target_date.trim().is_empty()
        || !state.project.notes_md.trim().is_empty();

    let action = form_dialog(
        ctx,
        FormDialogConfig {
            id: "project-dialog",
            title,
            save_label,
            save_enabled,
            disabled_reason,
            accent: crate::domain::settings::RgbColor::default_accent(),
            tokens,
        },
        |ui| {
            form_field(ui, "Title", true, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.project.title)
                        .hint_text("Project title")
                        .desired_width(f32::INFINITY),
                )
            });
            form_field(ui, "Description", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut state.project.description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Optional description"),
                )
            });

            more_details(ui, "project-more-details", has_details, |ui| {
                choice_field(
                    ui,
                    ChoiceFieldConfig {
                        id_salt: "project-status",
                        label: "Status",
                        options: &[
                            ProjectStatus::Active,
                            ProjectStatus::Paused,
                            ProjectStatus::Completed,
                            ProjectStatus::Cancelled,
                        ],
                        tokens,
                    },
                    &mut state.project.status,
                    ProjectStatus::label,
                    |_| "",
                );
                date_field(
                    ui,
                    "Start date",
                    &mut state.project.start_date,
                    None,
                    None,
                    tokens,
                );
                date_field(
                    ui,
                    "Target date",
                    &mut state.project.target_date,
                    None,
                    None,
                    tokens,
                );
                form_field(ui, "Notes", false, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.project.notes_md)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("Optional notes"),
                    )
                });
            });
        },
    );

    match action {
        FormDialogAction::Cancel => {
            state.project.clear();
            state.show_project_form = false;
        }
        FormDialogAction::Save => {
            let draft = state.project.to_draft();
            let result = if let Some(id) = state.project.id {
                project_service::update_project(services.db(), id, draft, &SystemClock)
            } else {
                project_service::create_project(services.db(), draft, &SystemClock)
            };
            match result {
                Ok(outcome) => {
                    let mut msg = if state.project.id.is_some() {
                        "Project updated."
                    } else {
                        "Project created."
                    }
                    .to_owned();
                    if let Some(w) = outcome.warnings.first() {
                        msg.push(' ');
                        msg.push_str(w);
                    }
                    state.feedback = Some(Feedback::success(msg));
                    state.project.clear();
                    state.show_project_form = false;
                }
                Err(e) => state.feedback = Some(Feedback::error(&e)),
            }
        }
        FormDialogAction::None => {}
    }
}

fn render_objective_form(
    ctx: &egui::Context,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let title = if state.objective.id.is_some() {
        "Edit objective"
    } else {
        "New objective"
    };
    let save_label = if state.objective.id.is_some() {
        "Save objective"
    } else {
        "Create objective"
    };
    let save_enabled = !state.objective.title.trim().is_empty();
    let disabled_reason = (!save_enabled).then_some("Enter a title to save.");
    let has_details = state.objective.status != ObjectiveStatus::Active
        || !state.objective.start_date.trim().is_empty()
        || !state.objective.target_date.trim().is_empty();

    let action = form_dialog(
        ctx,
        FormDialogConfig {
            id: "objective-dialog",
            title,
            save_label,
            save_enabled,
            disabled_reason,
            accent: crate::domain::settings::RgbColor::default_accent(),
            tokens,
        },
        |ui| {
            form_field(ui, "Title", true, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.objective.title)
                        .hint_text("Objective title")
                        .desired_width(f32::INFINITY),
                )
            });
            form_field(ui, "Description", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut state.objective.description)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("Optional description"),
                )
            });

            more_details(ui, "objective-more-details", has_details, |ui| {
                choice_field(
                    ui,
                    ChoiceFieldConfig {
                        id_salt: "objective-status",
                        label: "Status",
                        options: &[
                            ObjectiveStatus::Active,
                            ObjectiveStatus::Paused,
                            ObjectiveStatus::Completed,
                            ObjectiveStatus::Cancelled,
                        ],
                        tokens,
                    },
                    &mut state.objective.status,
                    ObjectiveStatus::label,
                    |_| "",
                );
                date_field(
                    ui,
                    "Start date",
                    &mut state.objective.start_date,
                    None,
                    None,
                    tokens,
                );
                date_field(
                    ui,
                    "Target date",
                    &mut state.objective.target_date,
                    None,
                    None,
                    tokens,
                );
            });
        },
    );

    match action {
        FormDialogAction::Cancel => {
            state.objective.clear();
            state.show_objective_form = false;
        }
        FormDialogAction::Save => {
            let draft = state.objective.to_draft();
            let result = if let Some(id) = state.objective.id {
                objective_service::update_objective(services.db(), id, draft, &SystemClock)
            } else {
                objective_service::create_objective(services.db(), draft, &SystemClock)
            };
            match result {
                Ok(_) => {
                    state.feedback = Some(Feedback::success(if state.objective.id.is_some() {
                        "Objective updated."
                    } else {
                        "Objective created."
                    }));
                    state.objective.clear();
                    state.show_objective_form = false;
                }
                Err(e) => state.feedback = Some(Feedback::error(&e)),
            }
        }
        FormDialogAction::None => {}
    }
}

fn render_project_links(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    project_id: EntityId,
    tokens: ThemeTokens,
) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Selected project links").strong());
    let competencies = competency_service::list_competencies(
        services.db(),
        crate::domain::competency::CompetencyFilter::default(),
        crate::domain::competency::CompetencySort::Name,
    )
    .unwrap_or_default();
    let linked_comp_ids =
        project_service::list_competency_ids(services.db(), project_id).unwrap_or_default();
    ui.label(
        egui::RichText::new("Competencies")
            .small()
            .color(tokens.text_muted),
    );
    if linked_comp_ids.is_empty() {
        ui.label(
            egui::RichText::new("No competencies linked.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for id in &linked_comp_ids {
            let name = competencies
                .iter()
                .find(|c| c.id == *id)
                .map(|c| c.name.as_str())
                .unwrap_or("Unknown competency");
            ui.horizontal(|ui| {
                ui.label(name);
                if ui.small_button("Unlink").clicked()
                    && let Err(e) =
                        project_service::unlink_competency(services.db(), project_id, *id)
                {
                    state.feedback = Some(Feedback::error(&e));
                }
            });
        }
    }
    ui.horizontal(|ui| {
        let lbl = ui.label("Find competency");
        ui.add(
            egui::TextEdit::singleline(&mut state.project_comp_filter)
                .hint_text("Filter competencies"),
        )
        .labelled_by(lbl.id);
        egui::ComboBox::from_id_salt("project-link-competency")
            .selected_text(
                state
                    .selected_project_competency
                    .and_then(|id| competencies.iter().find(|c| c.id == id))
                    .map(|c| c.name.as_str())
                    .unwrap_or("Select competency"),
            )
            .show_ui(ui, |ui| {
                let q = state.project_comp_filter.trim().to_lowercase();
                for c in competencies
                    .iter()
                    .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
                {
                    ui.selectable_value(
                        &mut state.selected_project_competency,
                        Some(c.id),
                        &c.name,
                    );
                }
            });
        if ui.button("Link competency").clicked()
            && let Some(id) = state.selected_project_competency
        {
            match project_service::link_competency(services.db(), project_id, id, &SystemClock) {
                Ok(()) => state.feedback = Some(Feedback::success("Competency linked to project.")),
                Err(e) => state.feedback = Some(Feedback::error(&e)),
            }
        }
    });

    ui.add_space(6.0);
    let knowledge = knowledge_service::list_knowledge_items(
        services.db(),
        &crate::domain::knowledge::KnowledgeFilter::default(),
        crate::domain::knowledge::KnowledgeSort::Name,
    )
    .unwrap_or_default();
    let linked_knowledge =
        project_service::list_knowledge_ids(services.db(), project_id).unwrap_or_default();
    ui.label(
        egui::RichText::new("Knowledge")
            .small()
            .color(tokens.text_muted),
    );
    if linked_knowledge.is_empty() {
        ui.label(
            egui::RichText::new("No knowledge linked.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for id in &linked_knowledge {
            let title = knowledge
                .iter()
                .find(|k| k.id == *id)
                .map(|k| k.title.as_str())
                .unwrap_or("Unknown knowledge item");
            ui.horizontal(|ui| {
                ui.label(title);
                if ui.small_button("Unlink").clicked()
                    && let Err(e) =
                        project_service::unlink_knowledge(services.db(), project_id, *id)
                {
                    state.feedback = Some(Feedback::error(&e));
                }
            });
        }
    }
    ui.horizontal(|ui| {
        let lbl = ui.label("Find knowledge");
        ui.add(
            egui::TextEdit::singleline(&mut state.project_knowledge_filter)
                .hint_text("Filter knowledge"),
        )
        .labelled_by(lbl.id);
        egui::ComboBox::from_id_salt("project-link-knowledge")
            .selected_text(
                state
                    .selected_project_knowledge
                    .and_then(|id| knowledge.iter().find(|k| k.id == id))
                    .map(|k| k.title.as_str())
                    .unwrap_or("Select knowledge item"),
            )
            .show_ui(ui, |ui| {
                let q = state.project_knowledge_filter.trim().to_lowercase();
                for k in knowledge
                    .iter()
                    .filter(|k| q.is_empty() || k.title.to_lowercase().contains(&q))
                {
                    ui.selectable_value(
                        &mut state.selected_project_knowledge,
                        Some(k.id),
                        &k.title,
                    );
                }
            });
        if ui.button("Link knowledge").clicked()
            && let Some(id) = state.selected_project_knowledge
        {
            match project_service::link_knowledge(services.db(), project_id, id, &SystemClock) {
                Ok(()) => state.feedback = Some(Feedback::success("Knowledge linked to project.")),
                Err(e) => state.feedback = Some(Feedback::error(&e)),
            }
        }
    });
}

fn render_objective_links(
    ui: &mut egui::Ui,
    state: &mut DevelopmentUi,
    services: &mut ServiceContext<'_>,
    objective_id: EntityId,
    tokens: ThemeTokens,
) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Selected objective links").strong());
    let competencies = competency_service::list_competencies(
        services.db(),
        crate::domain::competency::CompetencyFilter::default(),
        crate::domain::competency::CompetencySort::Name,
    )
    .unwrap_or_default();
    let linked =
        objective_service::list_competency_ids(services.db(), objective_id).unwrap_or_default();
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
                if ui.small_button("Unlink").clicked() {
                    let _ = objective_service::unlink_competency(services.db(), objective_id, *id);
                }
            });
        }
    }
    ui.horizontal(|ui| {
        let lbl = ui.label("Find competency");
        ui.add(
            egui::TextEdit::singleline(&mut state.objective_comp_filter)
                .hint_text("Filter competencies"),
        )
        .labelled_by(lbl.id);
        egui::ComboBox::from_id_salt("objective-link-competency")
            .selected_text(
                state
                    .selected_objective_competency
                    .and_then(|id| competencies.iter().find(|c| c.id == id))
                    .map(|c| c.name.as_str())
                    .unwrap_or("Select competency"),
            )
            .show_ui(ui, |ui| {
                let q = state.objective_comp_filter.trim().to_lowercase();
                for c in competencies
                    .iter()
                    .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
                {
                    ui.selectable_value(
                        &mut state.selected_objective_competency,
                        Some(c.id),
                        &c.name,
                    );
                }
            });
        if ui.button("Link competency").clicked()
            && let Some(id) = state.selected_objective_competency
        {
            match objective_service::link_competency(services.db(), objective_id, id, &SystemClock)
            {
                Ok(()) => {
                    state.feedback = Some(Feedback::success("Competency linked to objective."))
                }
                Err(e) => state.feedback = Some(Feedback::error(&e)),
            }
        }
    });

    ui.add_space(10.0);
    ui.label(egui::RichText::new("Engagement sessions").strong());
    let sessions = crate::services::engagement_service::list_sessions_for_objective(
        services.db(),
        objective_id,
    )
    .unwrap_or_default();
    if sessions.is_empty() {
        ui.label(
            egui::RichText::new("No engagement sessions linked to this objective.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for s in &sessions {
            ui.label(
                egui::RichText::new(format!("{} ({})", s.task_label, s.status.label()))
                    .small()
                    .color(tokens.text_primary),
            );
        }
    }
}

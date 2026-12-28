use std::collections::BTreeSet;

use crate::domain::enums::{KnowledgeKind, RelationDirection, StatusFilter};
use crate::domain::ids::EntityId;
use crate::domain::knowledge::{
    KnowledgeDetail, KnowledgeFilter, KnowledgeItem, KnowledgeSort, NewKnowledgeItem,
    UpdateKnowledgeItem,
};
use crate::infrastructure::clock::SystemClock;
use crate::services::{ServiceContext, competency_service, knowledge_service};
use crate::ui::components::form::{
    ChoiceFieldConfig, FormDialogAction, FormDialogConfig, choice_field, file_picker_field,
    form_dialog, form_field, more_details,
};
use crate::ui::feedback::{Candidate, Feedback, render_feedback, status_badge};
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone)]
pub struct KnowledgeDialog {
    pub id: Option<EntityId>,
    pub title: String,
    pub kind: KnowledgeKind,
    pub description: String,
    pub body_md: String,
    pub source_uri: String,
    pub local_file_path: String,
    pub error: Option<String>,
}

impl KnowledgeDialog {
    pub fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            kind: KnowledgeKind::Discipline,
            description: String::new(),
            body_md: String::new(),
            source_uri: String::new(),
            local_file_path: String::new(),
            error: None,
        }
    }

    pub fn edit(item: &KnowledgeItem) -> Self {
        Self {
            id: Some(item.id),
            title: item.title.clone(),
            kind: item.kind,
            description: item.description.clone().unwrap_or_default(),
            body_md: item.body_md.clone().unwrap_or_default(),
            source_uri: item.source_uri.clone().unwrap_or_default(),
            local_file_path: item.local_file_path.clone().unwrap_or_default(),
            error: None,
        }
    }

    fn title(&self) -> &'static str {
        if self.id.is_some() {
            "Edit knowledge item"
        } else {
            "New knowledge item"
        }
    }
}

impl Default for KnowledgeDialog {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
pub struct RelationDialog {
    pub source_id: EntityId,
    pub target: Option<EntityId>,
    pub label: String,
    pub symmetric: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LinkDialog {
    pub item_id: EntityId,
    pub selected: BTreeSet<EntityId>,
    pub candidates: Vec<Candidate>,
    pub error: Option<String>,
}

/// Transient state for the Knowledge page. Records are always loaded through
/// services; this module contains no SQL.
#[derive(Debug, Clone, Default)]
pub struct KnowledgeUi {
    pub filter: KnowledgeFilter,
    pub sort: KnowledgeSort,
    pub selected: Option<EntityId>,
    pub dialog: Option<KnowledgeDialog>,
    pub relation_dialog: Option<RelationDialog>,
    pub link_dialog: Option<LinkDialog>,
    pub feedback: Option<Feedback>,
}

pub fn render_knowledge(
    ui: &mut egui::Ui,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.heading("Knowledge");
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new("Disciplines, concepts, models, resources, and notes.")
            .color(tokens.text_muted),
    );
    ui.add_space(16.0);

    render_feedback(ui, &mut knowledge.feedback, tokens);

    let items = match knowledge_service::list_knowledge_items(
        services.db(),
        &knowledge.filter,
        knowledge.sort,
    ) {
        Ok(items) => items,
        Err(error) => {
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    ensure_selection(knowledge, &items);

    ui.horizontal_wrapped(|ui| {
        let search_label = ui.label("Search knowledge");
        let response = ui.add(
            egui::TextEdit::singleline(&mut knowledge.filter.search)
                .hint_text("Find by title or description")
                .desired_width(240.0),
        );
        response.labelled_by(search_label.id);

        let kind_label = ui.label("Type");
        egui::ComboBox::from_id_salt("knowledge_kind_filter")
            .selected_text(
                knowledge
                    .filter
                    .kind
                    .map_or("All types".to_owned(), |kind| kind.label().to_owned()),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut knowledge.filter.kind, None, "All types");
                for kind in KnowledgeKind::ALL {
                    ui.selectable_value(&mut knowledge.filter.kind, Some(kind), kind.label());
                }
            })
            .response
            .labelled_by(kind_label.id);

        let status_label = ui.label("Status");
        egui::ComboBox::from_id_salt("knowledge_status_filter")
            .selected_text(knowledge.filter.status.label())
            .show_ui(ui, |ui| {
                for status in StatusFilter::ALL {
                    ui.selectable_value(&mut knowledge.filter.status, status, status.label());
                }
            })
            .response
            .labelled_by(status_label.id);

        let sort_label = ui.label("Sort");
        egui::ComboBox::from_id_salt("knowledge_sort")
            .selected_text(knowledge.sort.label())
            .show_ui(ui, |ui| {
                for sort in KnowledgeSort::ALL {
                    ui.selectable_value(&mut knowledge.sort, sort, sort.label());
                }
            })
            .response
            .labelled_by(sort_label.id);

        if ui.button("Clear filters").clicked() {
            knowledge.filter = KnowledgeFilter::default();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("New knowledge item").clicked() {
                knowledge.dialog = Some(KnowledgeDialog::new());
            }
        });
    });
    ui.add_space(12.0);

    ui.columns(2, |columns| {
        render_list(&mut columns[0], knowledge, &items, tokens);
        render_detail(&mut columns[1], knowledge, services, tokens);
    });

    render_item_dialog(ui.ctx(), knowledge, services, tokens);
    render_relation_dialog(ui.ctx(), knowledge, services, tokens);
    render_link_dialog(ui.ctx(), knowledge, services, tokens);
}

fn ensure_selection(
    knowledge: &mut KnowledgeUi,
    items: &[crate::domain::knowledge::KnowledgeSummary],
) {
    if items.is_empty() {
        knowledge.selected = None;
    } else if !items.iter().any(|item| Some(item.id) == knowledge.selected) {
        knowledge.selected = Some(items[0].id);
    }
}

fn filter_is_active(filter: &KnowledgeFilter) -> bool {
    filter.status != StatusFilter::Active
        || filter.kind.is_some()
        || !filter.search.trim().is_empty()
}

fn render_list(
    ui: &mut egui::Ui,
    knowledge: &mut KnowledgeUi,
    items: &[crate::domain::knowledge::KnowledgeSummary],
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new("Items").strong());
    ui.add_space(4.0);

    if items.is_empty() {
        if filter_is_active(&knowledge.filter) {
            ui.label(
                egui::RichText::new("No knowledge items match the current filters.")
                    .color(tokens.text_muted),
            );
        } else {
            ui.label(egui::RichText::new("No knowledge items yet.").color(tokens.text_muted));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Choose a type and add the first item yourself.")
                    .small()
                    .color(tokens.text_muted),
            );
        }
        return;
    }

    for item in items {
        let suffix = if item.status.is_archived() {
            " · Archived"
        } else {
            ""
        };
        let label = format!("{} · {}{}", item.title, item.kind.label(), suffix);
        if ui
            .add_sized(
                [ui.available_width(), 40.0],
                egui::Button::new(label)
                    .selected(Some(item.id) == knowledge.selected)
                    .wrap(),
            )
            .clicked()
        {
            knowledge.selected = Some(item.id);
        }
    }
}

fn render_detail(
    ui: &mut egui::Ui,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(id) = knowledge.selected else {
        ui.label(
            egui::RichText::new("Select an item to view its details.").color(tokens.text_muted),
        );
        return;
    };
    let item = match knowledge_service::get_knowledge_item(services.db(), id) {
        Ok(item) => item,
        Err(error) => {
            knowledge.selected = None;
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    let detail = match knowledge_service::get_knowledge_detail(services.db(), id) {
        Ok(detail) => detail,
        Err(error) => {
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    ui.horizontal_wrapped(|ui| {
        ui.heading(&item.title);
        status_badge(ui, item.kind.label(), false, tokens);
        status_badge(ui, item.status.label(), item.is_archived(), tokens);
    });
    ui.add_space(6.0);
    if let Some(description) = &item.description {
        ui.label(description);
        ui.add_space(6.0);
    }
    if item.is_archived() {
        ui.label(
            egui::RichText::new("Archived. Restore this item to edit it again.")
                .small()
                .color(tokens.warning),
        );
    }
    let linked_projects =
        crate::services::project_service::list_projects_for_knowledge(services.db(), item.id)
            .unwrap_or_default();
    if !linked_projects.is_empty() {
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Linked projects").small().strong());
        for p in &linked_projects {
            let archived_tag = if p.status.is_archived() {
                " · Archived"
            } else {
                ""
            };
            ui.label(
                egui::RichText::new(format!(
                    "{} ({}{})",
                    p.title,
                    p.status.label(),
                    archived_tag
                ))
                .small()
                .color(tokens.text_muted),
            );
        }
    }

    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!item.is_archived(), egui::Button::new("Edit item"))
            .clicked()
        {
            knowledge.dialog = Some(KnowledgeDialog::edit(&item));
        }
        if item.is_archived() {
            if ui.button("Restore item").clicked() {
                Feedback::apply(
                    &mut knowledge.feedback,
                    knowledge_service::restore_knowledge_item(services.db(), id, &SystemClock),
                    "Knowledge item restored.",
                );
            }
        } else if ui.button("Archive item").clicked() {
            Feedback::apply(
                &mut knowledge.feedback,
                knowledge_service::archive_knowledge_item(services.db(), id, &SystemClock),
                "Knowledge item archived.",
            );
        }
        if ui
            .add_enabled(!item.is_archived(), egui::Button::new("Add relation"))
            .clicked()
        {
            knowledge.relation_dialog = Some(RelationDialog {
                source_id: id,
                target: None,
                label: String::new(),
                symmetric: false,
                error: None,
            });
        }
        if ui
            .add_enabled(
                !item.is_archived(),
                egui::Button::new("Manage competencies"),
            )
            .clicked()
        {
            open_link_dialog(knowledge, services, id);
        }
        if item.source_uri.is_some()
            && ui.button("Open source URL").clicked()
            && let Some(uri) = item
                .source_uri
                .as_deref()
                .and_then(|uri| KnowledgeItem::validate_source_uri(Some(uri)).ok())
                .flatten()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(uri));
        }
    });

    render_source_state(ui, &item, tokens);
    render_body(ui, &item);
    render_relations(ui, knowledge, services, &detail, tokens);
    render_linked_competencies(ui, &detail, tokens);
}

fn render_source_state(ui: &mut egui::Ui, item: &KnowledgeItem, tokens: ThemeTokens) {
    if let Some(uri) = &item.source_uri {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("Source URL: {uri}")).small());
        if KnowledgeItem::validate_source_uri(Some(uri)).is_err() {
            ui.label(
                egui::RichText::new("This address cannot be opened. The text was preserved.")
                    .small()
                    .color(tokens.warning),
            );
        }
    }
    if let Some(path) = &item.local_file_path {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("Local file: {path}")).small());
        if !std::path::Path::new(path).exists() {
            ui.label(
                egui::RichText::new("This file is currently missing. The reference was kept.")
                    .small()
                    .color(tokens.warning),
            );
        }
    }
}

fn render_body(ui: &mut egui::Ui, item: &KnowledgeItem) {
    let Some(body) = item
        .body_md
        .as_deref()
        .filter(|body| !body.trim().is_empty())
    else {
        return;
    };
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Notes").strong());
    ui.label(body);
}

fn render_relations(
    ui: &mut egui::Ui,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    detail: &KnowledgeDetail,
    tokens: ThemeTokens,
) {
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Related items").strong());
    if detail.related.is_empty() {
        ui.label(
            egui::RichText::new("No related items recorded.")
                .small()
                .color(tokens.text_muted),
        );
        return;
    }
    for related in &detail.related {
        let arrow = match related.direction {
            RelationDirection::Outgoing if related.symmetric => "<->",
            RelationDirection::Outgoing => "->",
            RelationDirection::Incoming if related.symmetric => "<->",
            RelationDirection::Incoming => "<-",
        };
        let suffix = if related.archived { " · Archived" } else { "" };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "{} {} {} ({}){}",
                related.title,
                arrow,
                related.label,
                related.kind.label(),
                suffix
            ));
            if !detail.item.is_archived()
                && ui
                    .add(egui::Button::new("Remove relation").small())
                    .clicked()
            {
                let result = if related.symmetric {
                    knowledge_service::remove_symmetric_relation(
                        services.db(),
                        detail.item.id,
                        related.item_id,
                        &related.label,
                    )
                } else if related.direction == RelationDirection::Outgoing {
                    knowledge_service::remove_relation(
                        services.db(),
                        detail.item.id,
                        related.item_id,
                        &related.label,
                    )
                } else {
                    knowledge_service::remove_relation(
                        services.db(),
                        related.item_id,
                        detail.item.id,
                        &related.label,
                    )
                };
                Feedback::apply(&mut knowledge.feedback, result, "Relation removed.");
            }
        });
    }
}

fn render_linked_competencies(ui: &mut egui::Ui, detail: &KnowledgeDetail, tokens: ThemeTokens) {
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Related competencies").strong());
    if detail.competencies.is_empty() {
        ui.label(
            egui::RichText::new("No competencies linked.")
                .small()
                .color(tokens.text_muted),
        );
        return;
    }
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

fn open_link_dialog(knowledge: &mut KnowledgeUi, services: &mut ServiceContext<'_>, id: EntityId) {
    let candidates = match competency_service::list_competencies(
        services.db(),
        crate::domain::competency::CompetencyFilter {
            status: StatusFilter::All,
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
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    let selected = match knowledge_service::competencies_for(services.db(), id) {
        Ok(values) => values.into_iter().map(|value| value.id).collect(),
        Err(error) => {
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    knowledge.link_dialog = Some(LinkDialog {
        item_id: id,
        selected,
        candidates,
        error: None,
    });
}

fn render_item_dialog(
    ctx: &egui::Context,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = knowledge.dialog.as_mut() else {
        return;
    };
    let save_enabled = !dialog.title.trim().is_empty();
    let disabled_reason = (!save_enabled).then_some("Enter a title to save.");
    let accent = crate::domain::settings::RgbColor::default_accent();
    let has_details = !dialog.body_md.trim().is_empty()
        || !dialog.source_uri.trim().is_empty()
        || !dialog.local_file_path.trim().is_empty();

    let action = form_dialog(
        ctx,
        FormDialogConfig {
            id: "knowledge-item-dialog",
            title: dialog.title(),
            save_label: "Save knowledge item",
            save_enabled,
            disabled_reason,
            accent,
            tokens,
        },
        |ui| {
            form_field(
                ui,
                "Title",
                true,
                None,
                dialog.error.as_deref(),
                tokens,
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut dialog.title)
                            .hint_text("Required")
                            .desired_width(f32::INFINITY),
                    )
                },
            );

            choice_field(
                ui,
                ChoiceFieldConfig {
                    id_salt: "knowledge_dialog_kind",
                    label: "Type",
                    options: &KnowledgeKind::ALL,
                    tokens,
                },
                &mut dialog.kind,
                KnowledgeKind::label,
                |k| match k {
                    KnowledgeKind::Discipline => "A broad field of study or subject.",
                    KnowledgeKind::Concept => "A specific idea, principle, or term.",
                    KnowledgeKind::Model => "A framework used to explain or reason.",
                    KnowledgeKind::Resource => "A book, paper, article, video, or course.",
                    KnowledgeKind::Note => "Your own explanation or observation.",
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

            more_details(ui, "knowledge-more-details", has_details, |ui| {
                form_field(ui, "Notes", false, None, None, tokens, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut dialog.body_md)
                            .hint_text("Optional longer notes")
                            .desired_width(f32::INFINITY)
                            .desired_rows(5),
                    )
                });
                form_field(
                    ui,
                    "Source link",
                    false,
                    Some("Optional web address"),
                    None,
                    tokens,
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut dialog.source_uri)
                                .hint_text("https://...")
                                .desired_width(f32::INFINITY),
                        )
                    },
                );
                file_picker_field(
                    ui,
                    "Local file",
                    &mut dialog.local_file_path,
                    Some("Optional file reference; missing files are kept."),
                    tokens,
                );
            });
        },
    );

    if action == FormDialogAction::Cancel {
        knowledge.dialog = None;
        return;
    }
    if action != FormDialogAction::Save {
        return;
    }

    let Some(dialog) = knowledge.dialog.take() else {
        return;
    };
    let saved_dialog = dialog.clone();
    let result = if let Some(id) = dialog.id {
        knowledge_service::update_knowledge_item(
            services.db(),
            id,
            UpdateKnowledgeItem {
                title: dialog.title,
                kind: dialog.kind,
                description: some_or_none(dialog.description),
                body_md: some_or_none(dialog.body_md),
                source_uri: some_or_none(dialog.source_uri),
                local_file_path: some_or_none(dialog.local_file_path),
            },
            &SystemClock,
        )
        .map(|outcome| outcome.value)
    } else {
        knowledge_service::create_knowledge_item(
            services.db(),
            NewKnowledgeItem {
                title: dialog.title,
                kind: dialog.kind,
                description: some_or_none(dialog.description),
                body_md: some_or_none(dialog.body_md),
                source_uri: some_or_none(dialog.source_uri),
                local_file_path: some_or_none(dialog.local_file_path),
            },
            &SystemClock,
        )
        .map(|outcome| outcome.value)
    };

    match result {
        Ok(item) => {
            knowledge.selected = Some(item.id);
            knowledge.filter.status = StatusFilter::Active;
            knowledge.feedback = Some(Feedback::success("Knowledge item saved."));
        }
        Err(error) => {
            let message = Feedback::error(&error).message;
            knowledge.dialog = Some(KnowledgeDialog {
                error: Some(message),
                ..dialog_without_error(&saved_dialog)
            });
        }
    }
}

fn dialog_without_error(dialog: &KnowledgeDialog) -> KnowledgeDialog {
    KnowledgeDialog {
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

fn render_relation_dialog(
    ctx: &egui::Context,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = knowledge.relation_dialog.as_mut() else {
        return;
    };
    let candidates: Vec<Candidate> = match knowledge_service::list_knowledge_items(
        services.db(),
        &KnowledgeFilter {
            status: StatusFilter::All,
            ..Default::default()
        },
        KnowledgeSort::Name,
    ) {
        Ok(items) => items
            .into_iter()
            .filter(|item| item.id != dialog.source_id)
            .map(|item| Candidate {
                id: item.id,
                name: item.title,
                archived: item.status.is_archived(),
            })
            .collect(),
        Err(error) => {
            knowledge.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    let mut add = false;
    let mut cancel = false;
    egui::Window::new("Add knowledge relation")
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let target_label = ui.label("Related item");
            egui::ComboBox::from_id_salt("knowledge_relation_target")
                .selected_text(
                    dialog
                        .target
                        .and_then(|id| candidates.iter().find(|item| item.id == id))
                        .map_or("Choose an item".to_owned(), |item| {
                            if item.archived {
                                format!("{} (Archived)", item.name)
                            } else {
                                item.name.clone()
                            }
                        }),
                )
                .show_ui(ui, |ui| {
                    for candidate in &candidates {
                        let mut selected = dialog.target == Some(candidate.id);
                        if ui
                            .selectable_value(
                                &mut selected,
                                true,
                                if candidate.archived {
                                    format!("{} (Archived)", candidate.name)
                                } else {
                                    candidate.name.clone()
                                },
                            )
                            .clicked()
                        {
                            dialog.target = Some(candidate.id);
                        }
                    }
                })
                .response
                .labelled_by(target_label.id);

            let label_label = ui.label("Relation label");
            ui.add(
                egui::TextEdit::singleline(&mut dialog.label)
                    .hint_text("Required, for example supports")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label_label.id);
            ui.checkbox(&mut dialog.symmetric, "Symmetric relation");

            if let Some(error) = &dialog.error {
                ui.label(egui::RichText::new(error).color(tokens.danger));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                add = ui.button("Save relation").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });

    if cancel {
        knowledge.relation_dialog = None;
        return;
    }
    if !add {
        return;
    }

    let Some(dialog) = knowledge.relation_dialog.clone() else {
        return;
    };
    let Some(target) = dialog.target else {
        knowledge.relation_dialog = Some(RelationDialog {
            error: Some("Choose a related item first.".to_owned()),
            ..dialog
        });
        return;
    };
    let result = if dialog.symmetric {
        knowledge_service::add_symmetric_relation(
            services.db(),
            dialog.source_id,
            target,
            &dialog.label,
            &SystemClock,
        )
    } else {
        knowledge_service::add_relation(
            services.db(),
            dialog.source_id,
            target,
            &dialog.label,
            &SystemClock,
        )
    };
    match result {
        Ok(()) => {
            knowledge.relation_dialog = None;
            knowledge.feedback = Some(Feedback::success("Relation added."));
        }
        Err(error) => {
            knowledge.relation_dialog = Some(RelationDialog {
                error: Some(Feedback::error(&error).message),
                ..dialog
            });
        }
    }
}

fn render_link_dialog(
    ctx: &egui::Context,
    knowledge: &mut KnowledgeUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = knowledge.link_dialog.as_mut() else {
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
            for candidate in &dialog.candidates.clone() {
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
        knowledge.link_dialog = None;
        return;
    }
    if !save {
        return;
    }

    let Some(dialog) = knowledge.link_dialog.take() else {
        return;
    };
    // Replace links in one transaction so a repeated click cannot duplicate rows.
    let ids: Vec<EntityId> = dialog.selected.into_iter().collect();
    let result =
        knowledge_service::set_competencies(services.db(), dialog.item_id, &ids, &SystemClock);
    Feedback::apply(&mut knowledge.feedback, result, "Competency links updated.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::enums::KnowledgeStatus;
    use crate::ui::feedback::format_date_utc;

    #[test]
    fn new_dialog_starts_with_a_required_title_and_first_type() {
        let dialog = KnowledgeDialog::new();
        assert!(dialog.id.is_none());
        assert!(dialog.title.is_empty());
        assert_eq!(dialog.kind, KnowledgeKind::Discipline);
        assert_eq!(dialog.title(), "New knowledge item");
    }

    #[test]
    fn blank_values_stay_absent_in_storage() {
        assert!(some_or_none(String::new()).is_none());
        assert!(some_or_none("   ".to_owned()).is_none());
        assert_eq!(some_or_none(" x ".to_owned()), Some(" x ".to_owned()));
    }

    #[test]
    fn default_state_has_no_selection_or_feedback() {
        let state = KnowledgeUi::default();
        assert!(state.selected.is_none());
        assert!(state.dialog.is_none());
        assert!(state.feedback.is_none());
        assert_eq!(state.filter.status, StatusFilter::Active);
    }

    #[test]
    fn statuses_render_with_a_date_fallback() {
        assert_eq!(format_date_utc(0), "1970-01-01");
        let _ = KnowledgeStatus::Active.label();
    }
}

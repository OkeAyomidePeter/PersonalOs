use crate::app_state::AppState;
use crate::domain::attribute::{AttributeFilter, AttributeSort};
use crate::domain::competency::{CompetencyFilter, CompetencySort};
use crate::domain::enums::TechniqueStatus;
use crate::domain::knowledge::{KnowledgeFilter, KnowledgeSort};
use crate::domain::technique::{TechniqueFilter, TechniqueSort};
use crate::services::{
    ServiceContext, attribute_service, competency_service, engagement_service, knowledge_service,
    objective_service, progression_service, project_service, review_service, search_service,
    technique_service,
};
use crate::storage::repositories::search_repo::SearchEntityType;
use crate::ui::capabilities::{
    CapabilityNavTarget, CapabilityTab, CompetencyDetailTab, EntityDialog, render_capabilities,
};
use crate::ui::components::buttons::{primary_button, secondary_button};
use crate::ui::components::cards::{colored_metric_tile, metric_tile, page_header, section_panel};
use crate::ui::components::empty_state::empty_state_panel;
use crate::ui::development::{DevelopmentTab, render_development};
use crate::ui::engagement::render_engagement;
use crate::ui::help::render_help;
use crate::ui::history::render_history;
use crate::ui::icons::Icon;
use crate::ui::knowledge::{KnowledgeDialog, render_knowledge};
use crate::ui::navigation::{Page, render_sidebar};
use crate::ui::onboarding::render_onboarding_modal;
use crate::ui::settings::render_settings;
use crate::ui::techniques::{TechniqueDialog, render_techniques};
use crate::ui::theme::{
    OUTLINE_WIDTH, Spacing, ThemeTokens, Typography, heading_font, paint_dashed_rect,
    readable_on_accent, to_color32,
};
use crate::ui::time_horizon::render_time_horizon_viewport;

/// Render the main application shell inside the root UI: header, responsive
/// sidebar, current page, and global dialogs.
pub fn render_app_shell(
    ui: &mut egui::Ui,
    state: &mut AppState,
    services: &mut ServiceContext<'_>,
) {
    let tokens = ThemeTokens::for_mode(state.settings.theme_mode);
    handle_global_shortcuts(ui.ctx(), state);

    let available_w = ui.ctx().content_rect().width();
    let sidebar_collapsed = available_w < 840.0;
    let sidebar_w = if sidebar_collapsed {
        Spacing::SIDEBAR_COLLAPSED_WIDTH
    } else {
        Spacing::SIDEBAR_WIDTH
    };
    let header_bg = to_color32(state.settings.accent);
    let header_fg = readable_on_accent(state.settings.accent);

    egui::Panel::top("app_header")
        .exact_size(Spacing::HEADER_HEIGHT)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(header_bg)
                .inner_margin(egui::Margin::symmetric(20, 0))
                .stroke(egui::Stroke::new(OUTLINE_WIDTH, tokens.border_strong)),
        )
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    egui::RichText::new(state.current_page.label())
                        .font(heading_font(18.0))
                        .strong()
                        .color(header_fg),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(env!("CARGO_PKG_VERSION"))
                            .small()
                            .color(header_fg),
                    );
                    ui.add_space(Spacing::XS);
                    if secondary_button(ui, "Time Horizon", tokens).clicked() {
                        state.time_horizon_open = !state.time_horizon_open;
                    }
                    if secondary_button(ui, "Search", tokens).clicked() {
                        state.search_open = true;
                        state.quick_add_open = false;
                    }
                    if primary_button(ui, "Quick Add", state.settings.accent).clicked() {
                        state.quick_add_open = true;
                        state.search_open = false;
                    }
                    if engagement_service::get_active_session(services.db())
                        .ok()
                        .flatten()
                        .is_some()
                        && secondary_button(ui, "Focus active", tokens).clicked()
                    {
                        state.navigate_to(Page::Engagement);
                    }
                });
            });
        });

    egui::Panel::left("app_sidebar")
        .exact_size(sidebar_w)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            egui::Frame::new()
                .fill(tokens.sidebar_bg)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .stroke(egui::Stroke::new(OUTLINE_WIDTH, tokens.border_strong)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    render_sidebar(ui, state, sidebar_collapsed, tokens)
                });
        });

    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(tokens.bg)
                .inner_margin(egui::Margin::same(Spacing::XL as i8)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(Spacing::CONTENT_MAX_WIDTH);
                    render_page(ui, state, services, tokens);
                });
        });

    if state.quick_add_open {
        render_quick_add_dialog(ui.ctx(), state, services, tokens);
    }
    if state.search_open {
        render_global_search_dialog(ui.ctx(), state, services, tokens);
    }
    if state.onboarding.open {
        render_onboarding_modal(
            ui.ctx(),
            &mut state.onboarding,
            &mut state.settings,
            services,
            tokens,
        );
    }
    if state.time_horizon_open {
        render_time_horizon_viewport(
            ui.ctx(),
            &mut state.time_horizon_open,
            &mut state.time_horizon,
            state.settings.accent,
            tokens,
        );
    }

    ui.ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            ui.scope_id().with("outer_window_border"),
        ))
        .rect_stroke(
            ui.ctx().content_rect(),
            egui::CornerRadius::ZERO,
            egui::Stroke::new(OUTLINE_WIDTH, tokens.outer_border),
            egui::StrokeKind::Inside,
        );
}

fn handle_global_shortcuts(ctx: &egui::Context, state: &mut AppState) {
    ctx.input(|input| {
        if input.modifiers.command && input.key_pressed(egui::Key::N) {
            state.quick_add_open = true;
            state.search_open = false;
        }
        if input.modifiers.command && input.key_pressed(egui::Key::K) {
            state.search_open = true;
            state.quick_add_open = false;
        }
        if input.key_pressed(egui::Key::Escape) {
            state.quick_add_open = false;
            state.quick_add_pick_competency = false;
            state.search_open = false;
        }
    });
}

fn render_quick_add_dialog(
    ctx: &egui::Context,
    state: &mut AppState,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let mut open = state.quick_add_open;
    let max_w = (ctx.content_rect().width() - 32.0).clamp(280.0, 440.0);
    egui::Window::new("Quick Add")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(max_w)
        .max_width(max_w)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if state.quick_add_pick_competency {
                ui.label(Typography::section_heading(
                    "Select a competency to assess",
                    tokens,
                ));
                ui.add_space(Spacing::XS);
                let competencies = competency_service::list_competencies(
                    services.db(),
                    CompetencyFilter::default(),
                    CompetencySort::Name,
                )
                .unwrap_or_default();
                if competencies.is_empty() {
                    ui.label(Typography::muted(
                        "No competencies exist yet. Create a competency first.",
                        tokens,
                    ));
                    ui.add_space(Spacing::SM);
                    if primary_button(ui, "Create a competency", state.settings.accent).clicked() {
                        state.quick_add_pick_competency = false;
                        activate_quick_add(state, "Competency");
                    }
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            for c in competencies {
                                if ui.selectable_label(false, &c.name).clicked() {
                                    state.capabilities.selected_competency = Some(c.id);
                                    state.quick_add_pick_competency = false;
                                    state.quick_add_open = false;
                                    state.navigate_to(Page::Capabilities);
                                    state.capabilities.tab = CapabilityTab::Competencies;
                                    state.capabilities.assessment_panel.show_tools = true;
                                    state.capabilities.assessment_panel.tool_tab =
                                        CompetencyDetailTab::Assessments;
                                }
                            }
                        });
                }
                ui.add_space(Spacing::SM);
                if secondary_button(ui, "Back", tokens).clicked() {
                    state.quick_add_pick_competency = false;
                }
                return;
            }

            ui.label(Typography::muted(
                "Choose the record type to create:",
                tokens,
            ));
            ui.add_space(Spacing::SM);
            let entries: &[(&str, &str)] = &[
                ("Attribute", "Broad capability area"),
                ("Competency", "Specific ability to practice and assess"),
                (
                    "Knowledge item",
                    "Discipline, concept, model, resource, or note",
                ),
                ("Technique", "Method to test for developing competencies"),
                ("Assessment", "Initial estimate or demonstrated evaluation"),
                ("Evidence", "Observable output, file, URL, or measurement"),
                ("Objective", "Specific intended outcome"),
                ("Project", "Larger body of work"),
                ("Review", "Free-form historical reflection"),
            ];
            for (label, hint) in entries {
                ui.horizontal(|ui| {
                    if secondary_button(ui, label, tokens).clicked() {
                        activate_quick_add(state, label);
                    }
                    ui.label(Typography::caption(*hint, tokens));
                });
            }
        });
    if !open {
        state.quick_add_open = false;
        state.quick_add_pick_competency = false;
    }
}

fn activate_quick_add(state: &mut AppState, kind: &str) {
    match kind {
        "Attribute" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Capabilities);
            state.capabilities.tab = CapabilityTab::Attributes;
            state.capabilities.dialog = Some(EntityDialog::new_attribute());
        }
        "Competency" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Capabilities);
            state.capabilities.tab = CapabilityTab::Competencies;
            state.capabilities.dialog = Some(EntityDialog::new_competency());
        }
        "Knowledge item" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Knowledge);
            state.knowledge.dialog = Some(KnowledgeDialog::new());
        }
        "Technique" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Techniques);
            state.techniques.dialog = Some(TechniqueDialog::new());
        }
        "Assessment" => {
            if state.capabilities.selected_competency.is_some() {
                state.quick_add_open = false;
                state.navigate_to(Page::Capabilities);
                state.capabilities.tab = CapabilityTab::Competencies;
                state.capabilities.assessment_panel.show_tools = true;
                state.capabilities.assessment_panel.tool_tab = CompetencyDetailTab::Assessments;
            } else {
                state.quick_add_pick_competency = true;
            }
        }
        "Evidence" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Development);
            state.development.tab = DevelopmentTab::Evidence;
            state.development.show_evidence_form = true;
        }
        "Objective" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Development);
            state.development.tab = DevelopmentTab::Objectives;
            state.development.show_objective_form = true;
            state.development.objective = Default::default();
        }
        "Project" => {
            state.quick_add_open = false;
            state.navigate_to(Page::Development);
            state.development.tab = DevelopmentTab::Projects;
            state.development.show_project_form = true;
            state.development.project = Default::default();
        }
        "Review" => {
            state.quick_add_open = false;
            state.navigate_to(Page::History);
            state.history.editing_review_id = None;
        }
        _ => {
            state.quick_add_open = false;
        }
    }
}

fn render_global_search_dialog(
    ctx: &egui::Context,
    state: &mut AppState,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let mut open = state.search_open;
    egui::Window::new("Search records")
        .open(&mut open)
        .collapsible(false)
        .default_width(500.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let lbl = ui.label("Query");
                ui.add(
                    egui::TextEdit::singleline(&mut state.search_query)
                        .hint_text("Search titles and names"),
                )
                .labelled_by(lbl.id);
                ui.checkbox(&mut state.search_include_archived, "Include archived");
            });
            ui.add_space(Spacing::SM);
            let trimmed = state.search_query.trim();
            if trimmed.is_empty() {
                ui.label(Typography::caption(
                    "Type to search attributes, competencies, knowledge, techniques, objectives, projects, and reviews.",
                    tokens,
                ));
            } else {
                match search_service::search_records(
                    services.db(),
                    trimmed,
                    &[],
                    state.search_include_archived,
                    25,
                ) {
                    Ok(hits) if hits.is_empty() => {
                        ui.label(Typography::muted("No matching records.", tokens));
                    }
                    Ok(hits) => {
                        egui::ScrollArea::vertical()
                            .max_height(300.0)
                            .show(ui, |ui| {
                                for hit in hits {
                                    let archived_tag = if hit.is_archived { " [archived]" } else { "" };
                                    let label = format!(
                                        "[{}] {}{}",
                                        hit.entity_type.label(),
                                        hit.title,
                                        archived_tag
                                    );
                                    if ui.selectable_label(false, label).clicked() {
                                        navigate_to_search_hit(state, hit.entity_type, hit.id);
                                        state.search_open = false;
                                    }
                                }
                            });
                    }
                    Err(err) => {
                        ui.colored_label(tokens.danger, format!("Search failed: {err}"));
                    }
                }
            }
        });
    if !open {
        state.search_open = false;
    }
}

fn navigate_to_search_hit(
    state: &mut AppState,
    entity_type: SearchEntityType,
    id: crate::domain::ids::EntityId,
) {
    match entity_type {
        SearchEntityType::Attribute => {
            state.navigate_to(Page::Capabilities);
            state.capabilities.tab = CapabilityTab::Attributes;
            state.capabilities.selected_attribute = Some(id);
        }
        SearchEntityType::Competency => {
            state.navigate_to(Page::Capabilities);
            state.capabilities.tab = CapabilityTab::Competencies;
            state.capabilities.selected_competency = Some(id);
        }
        SearchEntityType::KnowledgeItem => {
            state.navigate_to(Page::Knowledge);
            state.knowledge.selected = Some(id);
        }
        SearchEntityType::Technique => {
            state.navigate_to(Page::Techniques);
            state.techniques.selected = Some(id);
        }
        SearchEntityType::Objective => {
            state.navigate_to(Page::Development);
            state.development.selected_objective_id = Some(id);
        }
        SearchEntityType::Project => {
            state.navigate_to(Page::Development);
            state.development.selected_project_id = Some(id);
        }
        SearchEntityType::Review => {
            state.navigate_to(Page::History);
            state.history.selected_review_id = Some(id);
        }
    }
}

fn render_page(
    ui: &mut egui::Ui,
    state: &mut AppState,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    if !state.startup_warnings.is_empty() {
        render_warning_banner(ui, state, tokens);
        ui.add_space(Spacing::LG);
    }

    match state.current_page {
        Page::Overview => render_overview(ui, state, services, tokens),
        Page::Map => {
            crate::ui::map::render_map(ui, &mut state.map, services, tokens);
            if state.map.pending_create_skill {
                state.map.pending_create_skill = false;
                state.navigate_to(Page::Capabilities);
                state.capabilities.tab = CapabilityTab::Competencies;
                state.capabilities.dialog = Some(EntityDialog::new_competency());
            }
            if let Some((id, kind)) = state.map.pending_open.take() {
                use crate::services::map_service::MapNodeKind;
                match kind {
                    MapNodeKind::Attribute => {
                        state.navigate_to(Page::Capabilities);
                        state.capabilities.tab = CapabilityTab::Attributes;
                        state.capabilities.selected_attribute = Some(id);
                    }
                    MapNodeKind::Competency => {
                        state.navigate_to(Page::Capabilities);
                        state.capabilities.tab = CapabilityTab::Competencies;
                        state.capabilities.selected_competency = Some(id);
                    }
                    MapNodeKind::Assessment => {
                        state.navigate_to(Page::Capabilities);
                        state.capabilities.tab = CapabilityTab::Competencies;
                        if let Some(focus_id) = state.map.focus_id {
                            state.capabilities.selected_competency = Some(focus_id);
                        }
                        state.capabilities.assessment_panel.tool_tab =
                            CompetencyDetailTab::Assessments;
                    }
                    MapNodeKind::Evidence => {
                        state.navigate_to(Page::Capabilities);
                        state.capabilities.tab = CapabilityTab::Competencies;
                        if let Some(focus_id) = state.map.focus_id {
                            state.capabilities.selected_competency = Some(focus_id);
                        }
                        state.capabilities.assessment_panel.tool_tab =
                            CompetencyDetailTab::Evidence;
                    }
                    MapNodeKind::Knowledge => {
                        state.navigate_to(Page::Knowledge);
                        state.knowledge.selected = Some(id);
                    }
                    MapNodeKind::Technique => {
                        state.navigate_to(Page::Techniques);
                        state.techniques.selected = Some(id);
                    }
                    MapNodeKind::Project => {
                        state.navigate_to(Page::Development);
                        state.development.tab = DevelopmentTab::Projects;
                        state.development.selected_project_id = Some(id);
                    }
                    MapNodeKind::Objective => {
                        state.navigate_to(Page::Development);
                        state.development.tab = DevelopmentTab::Objectives;
                        state.development.selected_objective_id = Some(id);
                    }
                }
            }
        }
        Page::Capabilities => {
            render_capabilities(ui, &mut state.capabilities, services, tokens);
            if let Some(target) = state.capabilities.pending_nav.take() {
                match target {
                    CapabilityNavTarget::Knowledge(id) => {
                        state.navigate_to(Page::Knowledge);
                        state.knowledge.selected = Some(id);
                    }
                    CapabilityNavTarget::Technique(id) => {
                        state.navigate_to(Page::Techniques);
                        state.techniques.selected = Some(id);
                    }
                    CapabilityNavTarget::Objective(id) => {
                        state.navigate_to(Page::Development);
                        state.development.tab = DevelopmentTab::Objectives;
                        state.development.selected_objective_id = Some(id);
                    }
                    CapabilityNavTarget::Project(id) => {
                        state.navigate_to(Page::Development);
                        state.development.tab = DevelopmentTab::Projects;
                        state.development.selected_project_id = Some(id);
                    }
                    CapabilityNavTarget::Review(id) => {
                        state.navigate_to(Page::History);
                        state.history.selected_review_id = Some(id);
                    }
                    CapabilityNavTarget::Engagement => {
                        state.navigate_to(Page::Engagement);
                    }
                }
            }
        }
        Page::Knowledge => render_knowledge(ui, &mut state.knowledge, services, tokens),
        Page::Techniques => render_techniques(ui, &mut state.techniques, services, tokens),
        Page::Development => {
            render_development(ui, &mut state.development, services, tokens);
            if let Some(comp_id) = state.development.pending_competency_jump.take() {
                state.navigate_to(Page::Capabilities);
                state.capabilities.tab = CapabilityTab::Competencies;
                state.capabilities.selected_competency = Some(comp_id);
                state.capabilities.assessment_panel.show_tools = true;
                state.capabilities.assessment_panel.tool_tab = CompetencyDetailTab::Assessments;
            }
        }
        Page::Engagement => render_engagement(ui, &mut state.engagement, services, tokens),
        Page::History => render_history(
            ui,
            &mut state.history,
            state.settings.xp_enabled,
            services,
            tokens,
        ),
        Page::Help => {
            let mut restart = false;
            render_help(ui, state.settings.accent, tokens, &mut restart);
            if restart {
                state.onboarding.restart();
            }
        }
        Page::Settings => {
            let mut restart = false;
            render_settings(
                ui,
                &mut state.settings_ui,
                &mut state.settings,
                state.data_dirs.as_ref(),
                services,
                tokens,
                &mut restart,
            );
            if restart {
                state.onboarding.restart();
            }
        }
    }
}

fn render_overview(
    ui: &mut egui::Ui,
    state: &mut AppState,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let connection = services.db();
    page_header(
        ui,
        "Overview",
        "Your records and current development snapshot.",
        tokens,
        |ui| {
            if secondary_button(ui, "New record", tokens).clicked() {
                state.quick_add_open = true;
            }
        },
    );

    let attributes = attribute_service::list_attributes(
        connection,
        AttributeFilter::default(),
        AttributeSort::default(),
    )
    .unwrap_or_default();
    let competencies = competency_service::list_competencies(
        connection,
        CompetencyFilter::default(),
        CompetencySort::LatestUpdate,
    )
    .unwrap_or_default();
    let knowledge = knowledge_service::list_knowledge_items(
        connection,
        &KnowledgeFilter::default(),
        KnowledgeSort::default(),
    )
    .unwrap_or_default();
    let techniques = technique_service::list_techniques(
        connection,
        &TechniqueFilter::default(),
        TechniqueSort::default(),
    )
    .unwrap_or_default();
    let projects = project_service::list_projects(connection).unwrap_or_default();
    let objectives = objective_service::list_objectives(connection).unwrap_or_default();
    let reviews = review_service::list_reviews(connection).unwrap_or_default();

    let all_empty = attributes.is_empty()
        && competencies.is_empty()
        && knowledge.is_empty()
        && techniques.is_empty()
        && projects.is_empty()
        && objectives.is_empty()
        && reviews.is_empty();

    if all_empty {
        if empty_state_panel(
            ui,
            Icon::Overview,
            "Start with your own structure",
            "Create your first strength area, skill, knowledge item, or method to begin.",
            Some("Create an attribute"),
            state.settings.accent,
            tokens,
        ) {
            activate_quick_add(state, "Attribute");
        }
        ui.add_space(Spacing::MD);
        ui.horizontal_wrapped(|ui| {
            if secondary_button(ui, "Create a competency", tokens).clicked() {
                activate_quick_add(state, "Competency");
            }
            if secondary_button(ui, "Add a knowledge item", tokens).clicked() {
                activate_quick_add(state, "Knowledge item");
            }
            if secondary_button(ui, "Add a technique", tokens).clicked() {
                activate_quick_add(state, "Technique");
            }
            if secondary_button(ui, "Open Help Centre", tokens).clicked() {
                state.navigate_to(Page::Help);
            }
        });
        return;
    }

    // Factual metric strip (only real counts from SQLite)
    ui.horizontal_wrapped(|ui| {
        colored_metric_tile(
            ui,
            crate::ui::labels::ATTRIBUTES,
            &attributes.len().to_string(),
            None,
            tokens.tile_yellow,
            tokens,
        );
        ui.add_space(Spacing::SM);
        colored_metric_tile(
            ui,
            crate::ui::labels::SKILLS,
            &competencies.len().to_string(),
            None,
            tokens.tile_mint,
            tokens,
        );
        ui.add_space(Spacing::SM);
        colored_metric_tile(
            ui,
            "Knowledge",
            &knowledge.len().to_string(),
            None,
            tokens.tile_sky,
            tokens,
        );
        ui.add_space(Spacing::SM);
        colored_metric_tile(
            ui,
            "Projects",
            &projects.len().to_string(),
            None,
            tokens.tile_pink,
            tokens,
        );
        if state.settings.xp_enabled {
            ui.add_space(Spacing::SM);
            let balance = progression_service::get_balance(connection).unwrap_or(0);
            metric_tile(ui, "XP balance", &balance.to_string(), None, tokens);
        }
    });
    ui.add_space(Spacing::LG);

    if !competencies.is_empty() {
        section_panel(ui, tokens, |ui| {
            ui.label(Typography::section_heading(
                "Recently updated skills",
                tokens,
            ));
            ui.add_space(Spacing::SM);
            let accent_c = to_color32(state.settings.accent);
            for c in competencies.iter().take(5) {
                let filled_boxes: u8 = match c.displayed_level {
                    crate::domain::competency::DisplayedCompetencyLevel::Unassessed
                    | crate::domain::competency::DisplayedCompetencyLevel::Estimated { .. } => 0,
                    crate::domain::competency::DisplayedCompetencyLevel::Demonstrated {
                        level: lvl,
                        assessed_at_ms: _,
                    } => lvl.get(),
                };
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&c.name)
                            .strong()
                            .color(tokens.text_primary),
                    );
                    ui.add_space(Spacing::SM);
                    let (boxes_rect, _) =
                        ui.allocate_exact_size(egui::vec2(78.0, 14.0), egui::Sense::hover());
                    for i in 0..5u8 {
                        let box_rect = egui::Rect::from_min_size(
                            egui::pos2(boxes_rect.min.x + f32::from(i) * 16.0, boxes_rect.min.y),
                            egui::vec2(12.0, 12.0),
                        );
                        if filled_boxes == 0 {
                            paint_dashed_rect(
                                ui.painter(),
                                box_rect,
                                egui::Stroke::new(1.5, tokens.border_strong),
                            );
                        } else if i < filled_boxes {
                            ui.painter().rect(
                                box_rect,
                                egui::CornerRadius::ZERO,
                                accent_c,
                                egui::Stroke::new(2.0, tokens.border_strong),
                                egui::StrokeKind::Inside,
                            );
                        } else {
                            ui.painter().rect(
                                box_rect,
                                egui::CornerRadius::ZERO,
                                tokens.surface,
                                egui::Stroke::new(2.0, tokens.border_strong),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                    ui.label(Typography::caption(
                        c.displayed_level.display_text(),
                        tokens,
                    ));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if secondary_button(ui, "Open", tokens).clicked() {
                            state.navigate_to(Page::Capabilities);
                            state.capabilities.tab = CapabilityTab::Competencies;
                            state.capabilities.selected_competency = Some(c.id);
                        }
                    });
                });
                ui.add_space(Spacing::XS);
            }
        });
        ui.add_space(Spacing::MD);
    }

    let active_techniques: Vec<_> = techniques
        .iter()
        .filter(|t| {
            matches!(
                t.status,
                TechniqueStatus::Testing | TechniqueStatus::Adopted
            )
        })
        .collect();
    if !active_techniques.is_empty() {
        section_panel(ui, tokens, |ui| {
            ui.label(Typography::section_heading("Active techniques", tokens));
            ui.add_space(Spacing::XS);
            for t in active_techniques.iter().take(5) {
                ui.label(format!("{} · {}", t.name, t.status.label()));
            }
        });
        ui.add_space(Spacing::MD);
    }

    if !projects.is_empty() || !objectives.is_empty() {
        section_panel(ui, tokens, |ui| {
            if !projects.is_empty() {
                ui.label(Typography::section_heading("Recent projects", tokens));
                ui.add_space(Spacing::XS);
                for p in projects.iter().take(5) {
                    ui.label(format!("{} ({})", p.title, p.status.label()));
                }
            }
            if !projects.is_empty() && !objectives.is_empty() {
                ui.add_space(Spacing::MD);
            }
            if !objectives.is_empty() {
                ui.label(Typography::section_heading("Recent objectives", tokens));
                ui.add_space(Spacing::XS);
                for o in objectives.iter().take(5) {
                    ui.label(format!("{} ({})", o.title, o.status.label()));
                }
            }
        });
        ui.add_space(Spacing::MD);
    }

    if !reviews.is_empty() {
        section_panel(ui, tokens, |ui| {
            ui.label(Typography::section_heading("Recent reviews", tokens));
            ui.add_space(Spacing::XS);
            for r in reviews.iter().take(5) {
                ui.label(format!(
                    "{} [{}] · {}",
                    r.title, r.review_type, r.review_date
                ));
            }
        });
    }
}

fn render_warning_banner(ui: &mut egui::Ui, state: &mut AppState, tokens: ThemeTokens) {
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(egui::CornerRadius::ZERO)
        .stroke(egui::Stroke::new(1.0, tokens.warning))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new("Settings need attention")
                    .strong()
                    .color(tokens.warning),
            );
            for warning in &state.startup_warnings {
                ui.label(egui::RichText::new(warning).color(tokens.text_primary));
            }
            if secondary_button(ui, "Dismiss", tokens).clicked() {
                state.startup_warnings.clear();
            }
        });
}

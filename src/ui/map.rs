use std::collections::HashMap;

use eframe::egui;

use crate::domain::competency::CompetencySummary;
use crate::domain::ids::EntityId;
use crate::services::ServiceContext;
use crate::services::map_service::{self, MapNeighborhood, MapNode, MapNodeKind};
use crate::ui::components::teaching::{connection_chip, teaching_empty_state};
use crate::ui::theme::{OUTLINE_WIDTH, Spacing, ThemeTokens, Typography, paint_hard_shadow};

#[derive(Debug, Clone)]
pub struct MapUi {
    pub focus_id: Option<EntityId>,
    pub selected_node: Option<(EntityId, MapNodeKind)>,
    pub depth: u8,
    pub show_attributes: bool,
    pub show_knowledge: bool,
    pub show_techniques: bool,
    pub show_development: bool,
    pub show_assessments: bool,
    pub show_archived: bool,
    pub show_text_list: bool,
    pub cached: Option<MapNeighborhood>,
    focus_options: Vec<CompetencySummary>,
    pub dirty: bool,
    pub scene_rect: egui::Rect,
    pub pending_open: Option<(EntityId, MapNodeKind)>,
    pub pending_create_skill: bool,
    fit_view: bool,
    last_pass: u64,
    load_failed: bool,
}

impl Default for MapUi {
    fn default() -> Self {
        Self {
            focus_id: None,
            selected_node: None,
            depth: 2,
            show_attributes: true,
            show_knowledge: true,
            show_techniques: true,
            show_development: true,
            show_assessments: true,
            show_archived: false,
            show_text_list: false,
            cached: None,
            focus_options: Vec::new(),
            dirty: true,
            scene_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(960.0, 520.0)),
            pending_open: None,
            pending_create_skill: false,
            fit_view: true,
            last_pass: 0,
            load_failed: false,
        }
    }
}

impl MapUi {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn focus_on(&mut self, competency_id: EntityId) {
        self.focus_id = Some(competency_id);
        self.dirty = true;
        self.fit_view = true;
    }
}

pub fn render_map(
    ui: &mut egui::Ui,
    state: &mut MapUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    // Reload when coming back to this page, so changes made elsewhere show up.
    let pass = ui.ctx().cumulative_pass_nr();
    if pass > state.last_pass + 1 {
        state.dirty = true;
    }
    state.last_pass = pass;

    if state.dirty {
        state.focus_options =
            map_service::list_focus_skills(services.db(), state.show_archived).unwrap_or_default();
        match map_service::build_neighborhood(
            services.db(),
            state.focus_id,
            state.depth,
            state.show_archived,
        ) {
            Ok(found) => {
                if let Some(ref map) = found {
                    state.focus_id = Some(map.focus_id);
                    if let Some((sel_id, _)) = state.selected_node
                        && !map.nodes.iter().any(|n| n.id == sel_id)
                    {
                        state.selected_node = None;
                    }
                } else {
                    state.focus_id = None;
                    state.selected_node = None;
                }
                state.cached = found;
                state.load_failed = false;
            }
            Err(_) => {
                state.cached = None;
                state.selected_node = None;
                state.load_failed = true;
            }
        }
        state.dirty = false;
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(Typography::page_title("Map", tokens));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Fit view").clicked() {
                state.fit_view = true;
            }
            ui.checkbox(&mut state.show_text_list, "Text list");
            ui.separator();
            let near = ui.selectable_value(&mut state.depth, 1, "Direct links");
            let wide = ui.selectable_value(&mut state.depth, 2, "Wider");
            if near.changed() || wide.changed() {
                state.dirty = true;
                state.fit_view = true;
            }
        });
    });
    ui.add_space(Spacing::SM);

    if state.load_failed {
        ui.label("The map could not be loaded.");
        if ui.button("Try again").clicked() {
            state.focus_id = None;
            state.dirty = true;
        }
        return;
    }

    let Some(neighborhood) = state.cached.clone() else {
        if teaching_empty_state(
            ui,
            "No connections to map yet",
            "Links between strength areas, skills, knowledge, methods, projects, and assessments create the map.",
            "Cooking everyday meals -> How heat changes food",
            "Add a skill",
            tokens,
        ) {
            state.pending_create_skill = true;
        }
        return;
    };

    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new("Focus:")
                .strong()
                .color(tokens.text_primary),
        );
        let mut next_focus = None;
        egui::ComboBox::from_id_salt("map_focus_skill")
            .selected_text(&neighborhood.focus_title)
            .show_ui(ui, |ui| {
                for skill in &state.focus_options {
                    let label = if skill.status.is_archived() {
                        format!("{} (Archived)", skill.name)
                    } else {
                        skill.name.clone()
                    };
                    if ui
                        .selectable_label(state.focus_id == Some(skill.id), label)
                        .clicked()
                    {
                        next_focus = Some(skill.id);
                    }
                }
            });
        if let Some(id) = next_focus {
            state.selected_node = Some((id, MapNodeKind::Competency));
            state.focus_on(id);
        }
        ui.separator();
        ui.checkbox(&mut state.show_attributes, "Strength areas");
        ui.checkbox(&mut state.show_knowledge, "Knowledge");
        ui.checkbox(&mut state.show_techniques, "Methods");
        ui.checkbox(&mut state.show_development, "Projects & Objectives");
        ui.checkbox(&mut state.show_assessments, "Assessments & Proof");
        if ui
            .checkbox(&mut state.show_archived, "Show archived")
            .changed()
        {
            state.dirty = true;
            state.fit_view = true;
        }
        if let Some((sel_id, sel_kind)) = state.selected_node {
            ui.separator();
            if ui.button(format!("Open {}", sel_kind.label())).clicked() {
                state.pending_open = Some((sel_id, sel_kind));
            }
        }
    });
    ui.add_space(Spacing::SM);

    let visible_nodes: Vec<&MapNode> = neighborhood
        .nodes
        .iter()
        .filter(|n| match n.kind {
            MapNodeKind::Attribute => state.show_attributes,
            MapNodeKind::Competency => true,
            MapNodeKind::Knowledge => state.show_knowledge,
            MapNodeKind::Technique => state.show_techniques,
            MapNodeKind::Project | MapNodeKind::Objective => state.show_development,
            MapNodeKind::Assessment | MapNodeKind::Evidence => state.show_assessments,
        })
        .collect();

    if state.show_text_list {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for node in &visible_nodes {
                let label = match &node.subtitle {
                    Some(sub) => format!("[{}] {} ({sub})", node.kind.label(), node.title),
                    None => format!("[{}] {}", node.kind.label(), node.title),
                };
                ui.horizontal_wrapped(|ui| {
                    if connection_chip(ui, &label, tokens) {
                        state.selected_node = Some((node.id, node.kind));
                        if node.kind == MapNodeKind::Competency && !node.is_focus {
                            state.focus_on(node.id);
                        }
                    }
                    if ui.small_button("Open").clicked() {
                        state.pending_open = Some((node.id, node.kind));
                    }
                });
            }
        });
        return;
    }

    let positions = layout(&visible_nodes, &neighborhood);
    let node_size = egui::vec2(NODE_W, NODE_H);
    let show_proof_col = state.depth >= 2 && state.show_assessments;
    let right_edge = if show_proof_col {
        COL_X[3] + NODE_W
    } else {
        COL_X[2] + NODE_W
    };
    let bounds = positions
        .values()
        .fold(
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(right_edge, 40.0)),
            |all, &pos| all.union(egui::Rect::from_min_size(pos, node_size)),
        )
        .expand(24.0);
    if state.fit_view {
        state.scene_rect = bounds;
        state.fit_view = false;
    }

    let available = ui.available_size();
    let frame_height = (available.y - 8.0).max(160.0);
    egui::Frame::new()
        .fill(tokens.surface)
        .stroke(egui::Stroke::new(OUTLINE_WIDTH, tokens.border_strong))
        .corner_radius(egui::CornerRadius::ZERO)
        .show(ui, |ui| {
            ui.set_min_height(frame_height);
            let mut scene_rect = state.scene_rect;
            egui::Scene::new()
                .zoom_range(0.25..=2.0)
                .show(ui, &mut scene_rect, |ui| {
                    let painter = ui.painter();
                    let headers: &[&str] = if show_proof_col {
                        &["Strength areas", "Skills", "Linked to this skill", "Proof"]
                    } else {
                        &["Strength areas", "Skills", "Linked to this skill"]
                    };
                    for (x, header) in COL_X.into_iter().zip(headers.iter().copied()) {
                        painter.text(
                            egui::pos2(x, 20.0),
                            egui::Align2::LEFT_CENTER,
                            header,
                            egui::FontId::proportional(12.0),
                            tokens.text_muted,
                        );
                    }

                    let stroke = egui::Stroke::new(1.5, tokens.text_muted);
                    for edge in &neighborhood.edges {
                        if let (Some(&from), Some(&to)) =
                            (positions.get(&edge.from), positions.get(&edge.to))
                        {
                            draw_link(painter, from, to, stroke);
                        }
                    }

                    for node in &visible_nodes {
                        let Some(&pos) = positions.get(&node.id) else {
                            continue;
                        };
                        let rect = egui::Rect::from_min_size(pos, node_size);
                        let is_selected = state.selected_node == Some((node.id, node.kind));
                        let fill = if node.is_focus {
                            tokens.surface_raised
                        } else {
                            tokens.bg
                        };
                        let stroke_color = if is_selected || node.is_focus {
                            tokens.text_primary
                        } else {
                            tokens.border_subtle
                        };
                        paint_hard_shadow(painter, rect, tokens.shadow);
                        painter.rect(
                            rect,
                            egui::CornerRadius::ZERO,
                            fill,
                            egui::Stroke::new(OUTLINE_WIDTH, stroke_color),
                            egui::StrokeKind::Outside,
                        );
                        painter.text(
                            egui::pos2(rect.left() + 8.0, rect.top() + 14.0),
                            egui::Align2::LEFT_CENTER,
                            node.kind.label(),
                            egui::FontId::proportional(10.0),
                            tokens.text_muted,
                        );
                        let display_title = truncate_label(&node.title, 20);
                        painter.text(
                            egui::pos2(rect.left() + 8.0, rect.top() + 28.0),
                            egui::Align2::LEFT_CENTER,
                            &display_title,
                            egui::FontId::proportional(12.0),
                            tokens.text_primary,
                        );
                        if let Some(sub) = &node.subtitle {
                            let display_sub = truncate_label(sub, 22);
                            painter.text(
                                egui::pos2(rect.left() + 8.0, rect.top() + 44.0),
                                egui::Align2::LEFT_CENTER,
                                &display_sub,
                                egui::FontId::proportional(10.0),
                                tokens.text_muted,
                            );
                        }
                        let resp = ui.interact(
                            rect,
                            ui.scope_id().with(("map_node", node.id)),
                            egui::Sense::click(),
                        );
                        let hover = match &node.subtitle {
                            Some(sub) => format!("{} ({sub})", node.title),
                            None => node.title.clone(),
                        };
                        let resp = resp.on_hover_text(hover);
                        if resp.clicked() {
                            state.selected_node = Some((node.id, node.kind));
                            if node.kind == MapNodeKind::Competency && !node.is_focus {
                                state.focus_on(node.id);
                            }
                        }
                    }
                    if state.show_assessments && neighborhood.truncated_assessments > 0 {
                        painter.text(
                            egui::pos2(COL_X[2], bounds.bottom() - 12.0),
                            egui::Align2::LEFT_CENTER,
                            format!("+{} more assessments", neighborhood.truncated_assessments),
                            egui::FontId::proportional(11.0),
                            tokens.text_muted,
                        );
                    }
                });
            state.scene_rect = scene_rect;
        });
}

const COL_X: [f32; 4] = [0.0, 250.0, 500.0, 750.0];
const NODE_W: f32 = 170.0;
const NODE_H: f32 = 58.0;
const ROW_H: f32 = 76.0;
const TOP: f32 = 44.0;

fn row_y(row: usize) -> f32 {
    TOP + row as f32 * ROW_H
}

/// Strength areas, then skills, then everything linked to the focused skill, then proof.
fn layout(nodes: &[&MapNode], map: &MapNeighborhood) -> HashMap<EntityId, egui::Pos2> {
    let mut positions = HashMap::new();
    let mut rows = [0_usize; 3];

    let mut ordered = nodes.to_vec();
    ordered.sort_by_key(|n| {
        let group = match n.kind {
            MapNodeKind::Assessment => 0,
            MapNodeKind::Knowledge => 1,
            MapNodeKind::Technique => 2,
            MapNodeKind::Project => 3,
            MapNodeKind::Objective => 4,
            _ => 0,
        };
        (!n.is_focus, group)
    });

    for node in ordered {
        let column = match node.kind {
            MapNodeKind::Attribute => 0,
            MapNodeKind::Competency => 1,
            MapNodeKind::Evidence => continue,
            _ => 2,
        };
        positions.insert(node.id, egui::pos2(COL_X[column], row_y(rows[column])));
        rows[column] += 1;
    }

    // Proof sits level with its assessment where there is room.
    let mut next_row = 0_usize;
    for node in nodes.iter().filter(|n| n.kind == MapNodeKind::Evidence) {
        let assessment_row = map
            .edges
            .iter()
            .filter(|e| e.to == node.id)
            .find_map(|e| positions.get(&e.from))
            .map_or(0, |p| ((p.y - TOP) / ROW_H).round() as usize);
        let row = next_row.max(assessment_row);
        positions.insert(node.id, egui::pos2(COL_X[3], row_y(row)));
        next_row = row + 1;
    }
    positions
}

fn draw_link(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, stroke: egui::Stroke) {
    let mid = NODE_H * 0.5;
    if from.x < to.x {
        let start = egui::pos2(from.x + NODE_W, from.y + mid);
        painter.line_segment([start, egui::pos2(to.x, to.y + mid)], stroke);
    } else {
        // Same column: go round the left side so the line does not cross boxes.
        let start = egui::pos2(from.x, from.y + mid);
        let end = egui::pos2(to.x, to.y + mid);
        let rail = from.x - 14.0;
        painter.line_segment([start, egui::pos2(rail, start.y)], stroke);
        painter.line_segment([egui::pos2(rail, start.y), egui::pos2(rail, end.y)], stroke);
        painter.line_segment([egui::pos2(rail, end.y), end], stroke);
    }
}

fn truncate_label(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_owned()
    } else {
        let prefix: String = text.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{prefix}...")
    }
}

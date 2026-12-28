use std::collections::BTreeSet;

use crate::domain::assessment::{Assessment, AssessmentDraft, AssessmentKind};
use crate::domain::attribute::{
    AttributeDetail, AttributeFilter, AttributeSort, AttributeSummary, NewAttribute,
    UpdateAttribute,
};
use crate::domain::competency::{
    CompetencyDetail, CompetencyFilter, CompetencyLevel, CompetencySort, CompetencySummary,
    DisplayedCompetencyLevel, NewCompetency, RelatedCompetency, RubricCriterion, RubricDefinition,
    SUPPORTED_RUBRIC_VERSION, UpdateCompetency,
};
use crate::domain::enums::{
    CompetencyRelationType, CompetencyStatus, RelationDirection, StatusFilter,
};
use crate::domain::evidence::{Evidence, EvidenceType, NewEvidence, UpdateEvidence};
use crate::domain::ids::{EntityId, new_entity_id};
use crate::domain::technique::{TechniqueFilter, TechniqueSort};
use crate::errors::{AppError, to_user_message};
use crate::infrastructure::clock::{Clock, SystemClock};
use crate::services::{
    ServiceContext, assessment_service, attribute_service, competency_service, evidence_service,
    knowledge_service, objective_service, project_service, technique_service,
};
use crate::ui::components::form::{
    ChoiceFieldConfig, FormDialogAction, FormDialogConfig, choice_field, date_field,
    file_picker_field, form_dialog, form_field, more_details,
};
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityNavTarget {
    Knowledge(EntityId),
    Technique(EntityId),
    Objective(EntityId),
    Project(EntityId),
    Review(EntityId),
    Engagement,
}

/// The two halves of the Capabilities page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapabilityTab {
    #[default]
    Attributes,
    Competencies,
}

impl CapabilityTab {
    pub const ALL: [Self; 2] = [Self::Attributes, Self::Competencies];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Attributes => "Attributes",
            Self::Competencies => "Competencies",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackTone {
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Feedback {
    pub tone: FeedbackTone,
    pub message: String,
}

impl Feedback {
    fn success(message: impl Into<String>) -> Self {
        Self {
            tone: FeedbackTone::Success,
            message: message.into(),
        }
    }

    fn warning(message: impl Into<String>) -> Self {
        Self {
            tone: FeedbackTone::Error,
            message: message.into(),
        }
    }

    fn error(error: &AppError) -> Self {
        let message = to_user_message(error);
        Self {
            tone: FeedbackTone::Error,
            message: format!("{}: {}", message.title, message.detail),
        }
    }
}

/// A free-standing create/edit form. Attribute and competency forms share the
/// same fields; competency status is only rendered for competencies.
#[derive(Debug, Clone)]
pub struct EntityDialog {
    pub kind: CapabilityTab,
    pub entity_id: Option<EntityId>,
    pub name: String,
    pub description: String,
    pub status: CompetencyStatus,
    pub error: Option<String>,
}

impl EntityDialog {
    pub fn new_attribute() -> Self {
        Self {
            kind: CapabilityTab::Attributes,
            entity_id: None,
            name: String::new(),
            description: String::new(),
            status: CompetencyStatus::Active,
            error: None,
        }
    }

    pub fn edit_attribute(attribute: &crate::domain::attribute::Attribute) -> Self {
        Self {
            kind: CapabilityTab::Attributes,
            entity_id: Some(attribute.id),
            name: attribute.name.clone(),
            description: attribute.description.clone().unwrap_or_default(),
            status: CompetencyStatus::Active,
            error: None,
        }
    }

    pub fn new_competency() -> Self {
        Self {
            kind: CapabilityTab::Competencies,
            entity_id: None,
            name: String::new(),
            description: String::new(),
            status: CompetencyStatus::Active,
            error: None,
        }
    }

    pub fn edit_competency(competency: &crate::domain::competency::Competency) -> Self {
        Self {
            kind: CapabilityTab::Competencies,
            entity_id: Some(competency.id),
            name: competency.name.clone(),
            description: competency.description.clone().unwrap_or_default(),
            status: competency.status,
            error: None,
        }
    }

    fn title(&self) -> &'static str {
        match (self.kind, self.entity_id.is_some()) {
            (CapabilityTab::Attributes, false) => "New attribute",
            (CapabilityTab::Attributes, true) => "Edit attribute",
            (CapabilityTab::Competencies, false) => "New competency",
            (CapabilityTab::Competencies, true) => "Edit competency",
        }
    }

    fn save_label(&self) -> &'static str {
        match self.kind {
            CapabilityTab::Attributes => "Save attribute",
            CapabilityTab::Competencies => "Save competency",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LinkDialog {
    pub attribute_id: EntityId,
    pub attribute_name: String,
    pub selected: BTreeSet<EntityId>,
    pub candidates: Vec<LinkCandidate>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LinkCandidate {
    pub id: EntityId,
    pub name: String,
    pub archived: bool,
}

#[derive(Debug, Clone)]
pub struct RelationDialog {
    pub source_id: EntityId,
    pub source_name: String,
    pub target: Option<EntityId>,
    pub relation_type: CompetencyRelationType,
    pub candidates: Vec<LinkCandidate>,
    pub error: Option<String>,
}

/// Transient state for the Capabilities screen. All authoritative content lives
/// in SQLite and is loaded through the service layer.
#[derive(Debug, Clone)]
pub struct AssessmentDraftUi {
    pub kind: AssessmentKind,
    pub assessment_type: String,
    pub assessed_date_ymd: String,
    pub level_awarded: u8,
    pub confidence: String,
    pub summary: String,
    pub confirm_archived_competency: bool,
    pub attach_evidence_ids: Vec<EntityId>,
}

impl Default for AssessmentDraftUi {
    fn default() -> Self {
        Self {
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Recorded explanation".to_owned(),
            assessed_date_ymd: String::new(),
            level_awarded: 1,
            confidence: String::new(),
            summary: String::new(),
            confirm_archived_competency: false,
            attach_evidence_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvidenceDraftUi {
    pub editing_id: Option<EntityId>,
    pub title: String,
    pub evidence_type: EvidenceType,
    pub description: String,
    pub text_content: String,
    pub external_uri: String,
    pub local_file_path: String,
}

impl Default for EvidenceDraftUi {
    fn default() -> Self {
        Self {
            editing_id: None,
            title: String::new(),
            evidence_type: EvidenceType::Text,
            description: String::new(),
            text_content: String::new(),
            external_uri: String::new(),
            local_file_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompetencyDetailTab {
    #[default]
    Summary,
    Rubric,
    Assessments,
    Evidence,
}

impl CompetencyDetailTab {
    pub const ALL: [Self; 4] = [
        Self::Summary,
        Self::Rubric,
        Self::Assessments,
        Self::Evidence,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Summary => "Summary",
            Self::Rubric => "What good looks like",
            Self::Assessments => "Assessments",
            Self::Evidence => "Proof",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RubricCriterionDraft {
    pub id: EntityId,
    pub name: String,
    pub description: String,
    pub weight: String,
}

#[derive(Debug, Clone, Default)]
pub struct RubricEditorState {
    pub loaded_for: Option<EntityId>,
    pub criteria: Vec<RubricCriterionDraft>,
    pub new_name: String,
    pub new_description: String,
    pub new_weight: String,
    pub show_advanced: bool,
    pub error: Option<String>,
}

impl RubricEditorState {
    pub fn load_from_competency(&mut self, competency_id: EntityId, rubric_json: &str) {
        if self.loaded_for == Some(competency_id) {
            return;
        }
        self.reset_from_json(competency_id, rubric_json);
    }

    pub fn reset_from_json(&mut self, competency_id: EntityId, rubric_json: &str) {
        self.loaded_for = Some(competency_id);
        self.error = None;
        self.new_name.clear();
        self.new_description.clear();
        self.new_weight.clear();
        match RubricDefinition::parse_json(rubric_json) {
            Ok(def) => {
                self.criteria = def
                    .criteria
                    .into_iter()
                    .map(|c| RubricCriterionDraft {
                        id: c.id,
                        name: c.name,
                        description: c.description.unwrap_or_default(),
                        weight: c.weight.map(|w| w.to_string()).unwrap_or_default(),
                    })
                    .collect();
            }
            Err(err) => {
                self.criteria.clear();
                self.error = Some(format!(
                    "Stored rubric could not be read: {err}. Add criteria and save to replace it."
                ));
            }
        }
    }

    pub fn to_definition(&self) -> Result<RubricDefinition, String> {
        let mut out = Vec::with_capacity(self.criteria.len());
        for c in &self.criteria {
            let weight = if c.weight.trim().is_empty() {
                None
            } else {
                let parsed = c.weight.trim().parse::<u16>().map_err(|_| {
                    format!("Weight for '{}' must be a positive whole number.", c.name)
                })?;
                if parsed == 0 {
                    return Err(format!("Weight for '{}' must be at least 1.", c.name));
                }
                Some(parsed)
            };
            out.push(RubricCriterion {
                id: c.id,
                name: c.name.clone(),
                description: (!c.description.trim().is_empty()).then(|| c.description.clone()),
                weight,
            });
        }
        Ok(RubricDefinition {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: out,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct AssessmentPanelState {
    pub show_tools: bool,
    pub tool_tab: CompetencyDetailTab,
    pub loaded_for: Option<EntityId>,
    pub assessments: Vec<Assessment>,
    pub evidence: Vec<Evidence>,
    pub draft: AssessmentDraftUi,
    pub draft_error: Option<String>,
    pub evidence_draft: EvidenceDraftUi,
    pub rubric: RubricEditorState,
    pub selected_evidence_id: Option<EntityId>,
    pub void_reason: String,
}

#[derive(Debug, Clone)]
pub struct CapabilitiesUi {
    pub tab: CapabilityTab,
    pub attribute_filter: AttributeFilter,
    pub attribute_sort: AttributeSort,
    pub competency_filter: CompetencyFilter,
    pub competency_sort: CompetencySort,
    pub selected_attribute: Option<EntityId>,
    pub selected_competency: Option<EntityId>,
    pub attribute_choice: Option<EntityId>,
    pub dialog: Option<EntityDialog>,
    pub link_dialog: Option<LinkDialog>,
    pub relation_dialog: Option<RelationDialog>,
    pub assessment_panel: AssessmentPanelState,
    pub pending_nav: Option<CapabilityNavTarget>,
    pub feedback: Option<Feedback>,
}

impl Default for CapabilitiesUi {
    fn default() -> Self {
        Self {
            tab: CapabilityTab::Attributes,
            attribute_filter: AttributeFilter::default(),
            attribute_sort: AttributeSort::default(),
            competency_filter: CompetencyFilter::default(),
            competency_sort: CompetencySort::default(),
            selected_attribute: None,
            selected_competency: None,
            attribute_choice: None,
            dialog: None,
            link_dialog: None,
            relation_dialog: None,
            assessment_panel: AssessmentPanelState::default(),
            pending_nav: None,
            feedback: None,
        }
    }
}

/// Render the complete Capabilities page. Queries run through services; this
/// module contains no SQL.
pub fn render_capabilities(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.heading("Capabilities");
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(
            "Attributes group related abilities. Competencies are the specific abilities you develop and assess.",
        )
        .color(tokens.text_muted),
    );
    ui.add_space(16.0);

    ui.horizontal(|ui| {
        for tab in CapabilityTab::ALL {
            if ui
                .add(egui::Button::new(tab.label()).selected(caps.tab == tab))
                .clicked()
            {
                caps.tab = tab;
            }
        }
    });
    ui.add_space(12.0);

    if let Some(feedback) = caps.feedback.clone() {
        render_feedback(ui, caps, &feedback, tokens);
        ui.add_space(12.0);
    }

    match caps.tab {
        CapabilityTab::Attributes => render_attributes_tab(ui, caps, services, tokens),
        CapabilityTab::Competencies => render_competencies_tab(ui, caps, services, tokens),
    }

    render_entity_dialog(ui.ctx(), caps, services, tokens);
    render_link_dialog(ui.ctx(), caps, services, tokens);
    render_relation_dialog(ui.ctx(), caps, services, tokens);
}

fn render_feedback(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    feedback: &Feedback,
    tokens: ThemeTokens,
) {
    let accent = match feedback.tone {
        FeedbackTone::Success => tokens.success,
        FeedbackTone::Error => tokens.danger,
    };
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(egui::CornerRadius::same(9))
        .stroke(egui::Stroke::new(1.0, accent))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&feedback.message).color(tokens.text_primary));
                if ui.button("Dismiss message").clicked() {
                    caps.feedback = None;
                }
            });
        });
}

fn render_attributes_tab(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Search attributes");
        let response = ui.add(
            egui::TextEdit::singleline(&mut caps.attribute_filter.search)
                .hint_text("Find by name")
                .desired_width(220.0),
        );
        response.labelled_by(label.id);

        let status_label = ui.label("Status");
        egui::ComboBox::from_id_salt("attribute_status_filter")
            .selected_text(caps.attribute_filter.status.label())
            .show_ui(ui, |ui| {
                for status in StatusFilter::ALL {
                    ui.selectable_value(&mut caps.attribute_filter.status, status, status.label());
                }
            })
            .response
            .labelled_by(status_label.id);

        let sort_label = ui.label("Sort");
        egui::ComboBox::from_id_salt("attribute_sort")
            .selected_text(caps.attribute_sort.label())
            .show_ui(ui, |ui| {
                for sort in AttributeSort::ALL {
                    ui.selectable_value(&mut caps.attribute_sort, sort, sort.label());
                }
            })
            .response
            .labelled_by(sort_label.id);

        if ui.button("Clear filters").clicked() {
            caps.attribute_filter = AttributeFilter::default();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("New attribute").clicked() {
                caps.dialog = Some(EntityDialog::new_attribute());
            }
        });
    });

    ui.add_space(12.0);

    let attributes = match attribute_service::list_attributes(
        services.db(),
        caps.attribute_filter.clone(),
        caps.attribute_sort,
    ) {
        Ok(attributes) => attributes,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    ensure_attribute_selection(caps, &attributes);

    ui.columns(2, |columns| {
        egui::ScrollArea::vertical()
            .id_salt("attr_list_scroll")
            .auto_shrink([false, false])
            .show(&mut columns[0], |ui| {
                render_attribute_list(ui, caps, &attributes, tokens);
            });
        egui::ScrollArea::vertical()
            .id_salt("attr_detail_scroll")
            .auto_shrink([false, false])
            .show(&mut columns[1], |ui| {
                render_attribute_detail(ui, caps, services, tokens);
            });
    });
}

fn ensure_attribute_selection(caps: &mut CapabilitiesUi, attributes: &[AttributeSummary]) {
    if attributes.is_empty() {
        caps.selected_attribute = None;
    } else if !attributes
        .iter()
        .any(|attribute| Some(attribute.id) == caps.selected_attribute)
    {
        caps.selected_attribute = Some(attributes[0].id);
    }
}

fn attribute_filter_is_active(filter: &AttributeFilter) -> bool {
    filter.status != StatusFilter::Active || !filter.search.trim().is_empty()
}

fn competency_filter_is_active(filter: &CompetencyFilter) -> bool {
    filter.status != StatusFilter::Active
        || !filter.search.trim().is_empty()
        || !filter.attribute_ids.is_empty()
}

fn render_attribute_list(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    attributes: &[AttributeSummary],
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new("Attributes").strong());
    ui.add_space(4.0);

    if attributes.is_empty() {
        if attribute_filter_is_active(&caps.attribute_filter) {
            ui.label(
                egui::RichText::new("No attributes match the current filters.")
                    .color(tokens.text_muted),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Adjust the search, status, or clear the filters.")
                    .small()
                    .color(tokens.text_muted),
            );
        } else {
            ui.label(egui::RichText::new("No attributes yet.").color(tokens.text_muted));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Create an attribute to group related competencies.")
                    .small()
                    .color(tokens.text_muted),
            );
        }
        return;
    }

    for attribute in attributes {
        let selected = caps.selected_attribute == Some(attribute.id);
        let archived = if attribute.status.is_archived() {
            " · Archived"
        } else {
            ""
        };
        let label = format!(
            "{} · {} linked{}",
            attribute.name, attribute.linked_competency_count, archived
        );
        if ui
            .add_sized(
                [ui.available_width(), 40.0],
                egui::Button::new(label).selected(selected).wrap(),
            )
            .clicked()
        {
            caps.selected_attribute = Some(attribute.id);
        }
    }
}

fn render_attribute_detail(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(attribute_id) = caps.selected_attribute else {
        ui.label(
            egui::RichText::new("Select an attribute to view its details.")
                .color(tokens.text_muted),
        );
        return;
    };

    let detail = match attribute_service::get_attribute(services.db(), attribute_id) {
        Ok(detail) => detail,
        Err(error) => {
            caps.selected_attribute = None;
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    render_attribute_header(ui, caps, services, &detail, tokens);
}

fn render_attribute_header(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    detail: &AttributeDetail,
    tokens: ThemeTokens,
) {
    let attribute = &detail.attribute;
    ui.horizontal_wrapped(|ui| {
        ui.heading(&attribute.name);
        status_badge(
            ui,
            attribute.status.label(),
            attribute.is_archived(),
            tokens,
        );
    });

    if attribute.is_archived() {
        ui.label(
            egui::RichText::new("Archived. Restore this attribute to edit it again.")
                .small()
                .color(tokens.warning),
        );
    }

    if let Some(description) = &attribute.description {
        ui.add_space(6.0);
        ui.label(description);
    }

    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!attribute.is_archived(), egui::Button::new("Edit"))
            .clicked()
        {
            caps.dialog = Some(EntityDialog::edit_attribute(attribute));
        }
        if attribute.is_archived() {
            if ui.button("Restore attribute").clicked() {
                report(
                    caps,
                    attribute_service::restore_attribute(services.db(), attribute.id, &SystemClock),
                    "Attribute restored.",
                );
            }
        } else if ui.button("Archive attribute").clicked() {
            report(
                caps,
                attribute_service::archive_attribute(services.db(), attribute.id, &SystemClock),
                "Attribute archived. Use the Archived filter to find it again.",
            );
        }
        if ui
            .add_enabled(
                !attribute.is_archived(),
                egui::Button::new("Manage competencies"),
            )
            .clicked()
        {
            open_link_dialog(caps, services, attribute);
        }
    });

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(10.0);

    let assessed = detail
        .competencies
        .iter()
        .filter(|competency| !competency.displayed_level.is_unassessed())
        .count();
    let unassessed = detail.competencies.len().saturating_sub(assessed);
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} linked", detail.competencies.len()));
        ui.label(
            egui::RichText::new(format!("{assessed} assessed · {unassessed} unassessed"))
                .color(tokens.text_muted),
        );
    });

    ui.add_space(10.0);
    ui.label(egui::RichText::new("Linked competencies").strong());
    ui.add_space(4.0);
    if detail.competencies.is_empty() {
        ui.label(egui::RichText::new("No competencies linked yet.").color(tokens.text_muted));
    } else {
        for competency in &detail.competencies {
            render_attribute_competency_row(ui, caps, competency, tokens);
        }
    }

    ui.add_space(14.0);
    ui.label(egui::RichText::new("Recent assessment activity").strong());
    ui.add_space(4.0);
    let linked_ids: Vec<EntityId> = detail.competencies.iter().map(|c| c.id).collect();
    match assessment_service::attribute_assessment_activity(services.db(), &linked_ids) {
        Ok(assessment_service::AttributeAssessmentActivity::NoActivity) => {
            ui.label(
                egui::RichText::new("No assessment activity recorded yet.")
                    .color(tokens.text_muted),
            );
        }
        Ok(assessment_service::AttributeAssessmentActivity::EstimatesOnly {
            estimate_count,
            latest_assessed_at_ms,
        }) => {
            ui.label(
                egui::RichText::new(format!(
                    "{estimate_count} initial estimate(s) recorded (latest {}). No demonstrated assessments yet.",
                    super::feedback::format_date_utc(latest_assessed_at_ms)
                ))
                .color(tokens.text_muted),
            );
        }
        Ok(assessment_service::AttributeAssessmentActivity::Demonstrated {
            demonstrated_count,
            estimate_count,
            latest_assessed_at_ms,
        }) => {
            ui.label(
                egui::RichText::new(format!(
                    "{demonstrated_count} demonstrated assessment(s) and {estimate_count} estimate(s) across linked competencies (latest {}).",
                    super::feedback::format_date_utc(latest_assessed_at_ms)
                ))
                .color(tokens.text_muted),
            );
        }
        Err(err) => {
            ui.label(
                egui::RichText::new(format!("Could not load assessment activity: {err}"))
                    .color(tokens.danger),
            );
        }
    }
}

fn render_attribute_competency_row(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    competency: &CompetencySummary,
    tokens: ThemeTokens,
) {
    let archived = if competency.status.is_archived() {
        " · Archived"
    } else {
        ""
    };
    let label = format!(
        "{} — {}{}",
        competency.name,
        competency.displayed_level.display_text(),
        archived
    );
    if ui.add(egui::Button::new(label).frame(false)).clicked() {
        caps.tab = CapabilityTab::Competencies;
        caps.selected_competency = Some(competency.id);
    }
    if let Some(desc) = &competency.description {
        let snippet: String = desc.chars().take(120).collect();
        ui.label(
            egui::RichText::new(snippet)
                .small()
                .color(tokens.text_muted),
        );
    }
    ui.label(
        egui::RichText::new(format!(
            "Last assessed: {}",
            last_assessed_label(competency)
        ))
        .small()
        .color(tokens.text_muted),
    );
}

fn render_competencies_tab(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let all_attributes = match attribute_service::list_attributes(
        services.db(),
        AttributeFilter {
            status: StatusFilter::All,
            search: String::new(),
        },
        AttributeSort::Name,
    ) {
        Ok(attributes) => attributes,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Search competencies");
        let response = ui.add(
            egui::TextEdit::singleline(&mut caps.competency_filter.search)
                .hint_text("Find by name")
                .desired_width(200.0),
        );
        response.labelled_by(label.id);

        let status_label = ui.label("Status");
        egui::ComboBox::from_id_salt("competency_status_filter")
            .selected_text(caps.competency_filter.status.label())
            .show_ui(ui, |ui| {
                for status in StatusFilter::ALL {
                    ui.selectable_value(&mut caps.competency_filter.status, status, status.label());
                }
            })
            .response
            .labelled_by(status_label.id);

        let sort_label = ui.label("Sort");
        egui::ComboBox::from_id_salt("competency_sort")
            .selected_text(caps.competency_sort.label())
            .show_ui(ui, |ui| {
                for sort in CompetencySort::ALL {
                    ui.selectable_value(&mut caps.competency_sort, sort, sort.label());
                }
            })
            .response
            .labelled_by(sort_label.id);

        let attribute_filter_label_response = ui.label("Attribute filter");
        egui::ComboBox::from_id_salt("competency_attribute_filter")
            .selected_text(attribute_filter_label(caps, &all_attributes))
            .show_ui(ui, |ui| {
                for attribute in &all_attributes {
                    let mut selected = caps.competency_filter.attribute_ids.contains(&attribute.id);
                    let label = if attribute.status.is_archived() {
                        format!("{} (archived)", attribute.name)
                    } else {
                        attribute.name.clone()
                    };
                    if ui.checkbox(&mut selected, label).changed() {
                        if selected {
                            caps.competency_filter.attribute_ids.push(attribute.id);
                        } else {
                            caps.competency_filter
                                .attribute_ids
                                .retain(|id| *id != attribute.id);
                        }
                    }
                }
            })
            .response
            .labelled_by(attribute_filter_label_response.id);

        if ui.button("Clear filters").clicked() {
            caps.competency_filter = CompetencyFilter::default();
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("New competency").clicked() {
                caps.dialog = Some(EntityDialog::new_competency());
            }
        });
    });

    ui.add_space(12.0);

    let competencies = match competency_service::list_competencies(
        services.db(),
        caps.competency_filter.clone(),
        caps.competency_sort,
    ) {
        Ok(competencies) => competencies,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    ensure_competency_selection(caps, &competencies);

    ui.columns(2, |columns| {
        render_competency_list(&mut columns[0], caps, &competencies, tokens);
        render_competency_detail(&mut columns[1], caps, services, &all_attributes, tokens);
    });
}

fn attribute_filter_label(caps: &CapabilitiesUi, attributes: &[AttributeSummary]) -> String {
    if caps.competency_filter.attribute_ids.is_empty() {
        return "Any attribute".to_owned();
    }
    let names: Vec<&str> = attributes
        .iter()
        .filter(|attribute| caps.competency_filter.attribute_ids.contains(&attribute.id))
        .map(|attribute| attribute.name.as_str())
        .collect();
    if names.is_empty() {
        "Any attribute".to_owned()
    } else if names.len() == 1 {
        names[0].to_owned()
    } else {
        format!("{} attributes", names.len())
    }
}

fn ensure_competency_selection(caps: &mut CapabilitiesUi, competencies: &[CompetencySummary]) {
    if competencies.is_empty() {
        caps.selected_competency = None;
    } else if !competencies
        .iter()
        .any(|competency| Some(competency.id) == caps.selected_competency)
    {
        caps.selected_competency = Some(competencies[0].id);
    }
}

fn render_competency_list(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    competencies: &[CompetencySummary],
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new("Competencies").strong());
    ui.add_space(4.0);

    if competencies.is_empty() {
        if competency_filter_is_active(&caps.competency_filter) {
            ui.label(
                egui::RichText::new("No competencies match the current filters.")
                    .color(tokens.text_muted),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Adjust the search, status, or clear the filters.")
                    .small()
                    .color(tokens.text_muted),
            );
        } else {
            ui.label(egui::RichText::new("No competencies yet.").color(tokens.text_muted));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Create a competency to describe a specific ability.")
                    .small()
                    .color(tokens.text_muted),
            );
        }
        return;
    }

    for competency in competencies {
        let selected = caps.selected_competency == Some(competency.id);
        let archived = if competency.status.is_archived() {
            " · Archived"
        } else {
            ""
        };
        let label = format!(
            "{} · {}{}",
            competency.name,
            competency.displayed_level.display_text(),
            archived
        );
        if ui
            .add_sized(
                [ui.available_width(), 40.0],
                egui::Button::new(label).selected(selected).wrap(),
            )
            .clicked()
        {
            if caps.selected_competency != Some(competency.id) {
                caps.assessment_panel = AssessmentPanelState::default();
            }
            caps.selected_competency = Some(competency.id);
        }
    }
}

fn render_competency_detail(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    all_attributes: &[AttributeSummary],
    tokens: ThemeTokens,
) {
    let Some(competency_id) = caps.selected_competency else {
        ui.label(
            egui::RichText::new("Select a competency to view its details.")
                .color(tokens.text_muted),
        );
        return;
    };

    let detail = match competency_service::get_competency_detail(services.db(), competency_id) {
        Ok(detail) => detail,
        Err(error) => {
            caps.selected_competency = None;
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };

    let competency = &detail.competency;
    ui.horizontal_wrapped(|ui| {
        ui.heading(&competency.name);
        status_badge(
            ui,
            competency.status.label(),
            competency.is_archived(),
            tokens,
        );
    });

    if competency.is_archived() {
        ui.label(
            egui::RichText::new("Archived. Restore this competency to edit it again.")
                .small()
                .color(tokens.warning),
        );
    }

    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!competency.is_archived(), egui::Button::new("Edit"))
            .clicked()
        {
            caps.dialog = Some(EntityDialog::edit_competency(competency));
        }
        if competency.is_archived() {
            if ui.button("Restore competency").clicked() {
                report(
                    caps,
                    competency_service::restore_competency(
                        services.db(),
                        competency.id,
                        &SystemClock,
                    ),
                    "Competency restored.",
                );
            }
        } else if ui.button("Archive competency").clicked() {
            report(
                caps,
                competency_service::archive_competency(services.db(), competency.id, &SystemClock),
                "Competency archived. Use the Archived filter to find it again.",
            );
        }
    });

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(10.0);

    ui.label(egui::RichText::new("Current level").strong());
    let current_level = assessment_service::get_current_level(services.db(), competency.id)
        .unwrap_or(DisplayedCompetencyLevel::Unassessed);
    ui.label(
        egui::RichText::new(format!(
            "{} · Last assessment: {}",
            match current_level {
                DisplayedCompetencyLevel::Unassessed => "Unassessed".to_owned(),
                DisplayedCompetencyLevel::Estimated { level, .. } =>
                    format!("Estimated: {}", level.label()),
                DisplayedCompetencyLevel::Demonstrated { level, .. } =>
                    format!("Demonstrated: {}", level.label()),
            },
            last_assessed_competency_label(&detail)
        ))
        .color(tokens.text_muted),
    );
    ui.label(
        egui::RichText::new(
            "Estimated and demonstrated levels appear here once assessments are recorded.",
        )
        .small()
        .color(tokens.text_muted),
    );

    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        for tab in CompetencyDetailTab::ALL {
            ui.selectable_value(&mut caps.assessment_panel.tool_tab, tab, tab.label());
        }
    });
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);

    if caps.assessment_panel.loaded_for != Some(competency.id) {
        caps.assessment_panel
            .rubric
            .load_from_competency(competency.id, &competency.rubric_json);
        refresh_assessment_panel_data(caps, services, competency.id);
    }

    match caps.assessment_panel.tool_tab {
        CompetencyDetailTab::Summary => {
            if let Some(description) = &competency.description {
                ui.label(description);
                ui.add_space(10.0);
            }
            render_competency_completeness_record(ui, caps, &detail, tokens);
            ui.add_space(12.0);
            render_competency_attributes(ui, caps, services, &detail, all_attributes, tokens);
            ui.add_space(14.0);
            render_related_competencies(ui, caps, services, &detail, tokens);
            ui.add_space(14.0);
            render_competency_cross_links(ui, caps, services, competency.id, tokens);
        }
        CompetencyDetailTab::Rubric => {
            render_rubric_editor(ui, caps, services, competency, tokens);
        }
        CompetencyDetailTab::Assessments => {
            render_record_assessment_tab(ui, caps, services, competency, tokens);
            ui.add_space(14.0);
            ui.separator();
            ui.add_space(8.0);
            render_assessment_history_tab(ui, caps, services, competency, tokens);
        }
        CompetencyDetailTab::Evidence => {
            render_evidence_tab(ui, caps, services, tokens);
        }
    }
}

fn render_competency_attributes(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    detail: &CompetencyDetail,
    all_attributes: &[AttributeSummary],
    tokens: ThemeTokens,
) {
    let competency = &detail.competency;
    ui.label(egui::RichText::new("Linked attributes").strong());
    ui.add_space(4.0);

    if detail.attributes.is_empty() {
        ui.label(egui::RichText::new("No attributes linked.").color(tokens.text_muted));
    } else {
        for attribute in &detail.attributes {
            ui.horizontal_wrapped(|ui| {
                let suffix = if attribute.status.is_archived() {
                    " (archived)"
                } else {
                    ""
                };
                ui.label(format!("{}{}", attribute.name, suffix));
                if ui
                    .add_enabled(
                        !competency.is_archived(),
                        egui::Button::new("Unlink").small(),
                    )
                    .clicked()
                {
                    report(
                        caps,
                        competency_service::unlink_attribute(
                            services.db(),
                            competency.id,
                            attribute.id,
                        ),
                        "Attribute unlinked.",
                    );
                }
            });
        }
    }

    let linked: BTreeSet<EntityId> = detail
        .attributes
        .iter()
        .map(|attribute| attribute.id)
        .collect();
    let candidates: Vec<&AttributeSummary> = all_attributes
        .iter()
        .filter(|attribute| !linked.contains(&attribute.id))
        .collect();
    if candidates.is_empty() || competency.is_archived() {
        return;
    }

    if !caps
        .attribute_choice
        .is_some_and(|choice| candidates.iter().any(|candidate| candidate.id == choice))
    {
        caps.attribute_choice = candidates.first().map(|candidate| candidate.id);
    }

    ui.horizontal_wrapped(|ui| {
        let attribute_label = ui.label("Attribute");
        egui::ComboBox::from_id_salt("competency_link_attribute")
            .selected_text(
                caps.attribute_choice
                    .and_then(|choice| {
                        candidates
                            .iter()
                            .find(|candidate| candidate.id == choice)
                            .map(|candidate| candidate.name.clone())
                    })
                    .unwrap_or_else(|| "Select attribute".to_owned()),
            )
            .show_ui(ui, |ui| {
                for candidate in &candidates {
                    let suffix = if candidate.status.is_archived() {
                        " (archived)"
                    } else {
                        ""
                    };
                    ui.selectable_value(
                        &mut caps.attribute_choice,
                        Some(candidate.id),
                        format!("{}{}", candidate.name, suffix),
                    );
                }
            })
            .response
            .labelled_by(attribute_label.id);
        if ui.button("Link attribute").clicked()
            && let Some(attribute_id) = caps.attribute_choice
        {
            report(
                caps,
                competency_service::link_attribute(
                    services.db(),
                    competency.id,
                    attribute_id,
                    &SystemClock,
                ),
                "Attribute linked.",
            );
        }
    });
}

fn render_related_competencies(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    detail: &CompetencyDetail,
    tokens: ThemeTokens,
) {
    let competency = &detail.competency;
    ui.label(egui::RichText::new("Related competencies").strong());
    ui.add_space(4.0);

    if detail.related.is_empty() {
        ui.label(egui::RichText::new("No related competencies yet.").color(tokens.text_muted));
    } else {
        for related in &detail.related {
            ui.horizontal_wrapped(|ui| {
                ui.label(related_label(related, competency.name.as_str()));
                let archived = if related.status.is_archived() {
                    " (archived)"
                } else {
                    ""
                };
                if !archived.is_empty() {
                    ui.label(egui::RichText::new(archived).small().color(tokens.warning));
                }
                if ui
                    .add_enabled(
                        !competency.is_archived(),
                        egui::Button::new("Remove").small(),
                    )
                    .clicked()
                {
                    let (source, target) = match related.direction {
                        RelationDirection::Outgoing => (competency.id, related.competency_id),
                        RelationDirection::Incoming => (related.competency_id, competency.id),
                    };
                    report(
                        caps,
                        competency_service::remove_relation(
                            services.db(),
                            source,
                            target,
                            related.relation_type,
                        ),
                        "Relation removed.",
                    );
                }
            });
        }
    }

    if competency.is_archived() {
        return;
    }
    if ui.button("Add relation").clicked() {
        open_relation_dialog(caps, services, competency.id, competency.name.as_str());
    }
}

fn related_label(related: &RelatedCompetency, current_name: &str) -> String {
    match related.direction {
        RelationDirection::Outgoing => {
            format!("{} -> {}", related.relation_type.label(), related.name)
        }
        RelationDirection::Incoming => format!(
            "{} -> {} ({})",
            related.name,
            current_name,
            related.relation_type.label()
        ),
    }
}

fn render_entity_dialog(
    ctx: &egui::Context,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = caps.dialog.as_mut() else {
        return;
    };

    let save_enabled = !dialog.name.trim().is_empty();
    let disabled_reason = (!save_enabled).then_some("Enter a name to save.");
    let accent = crate::domain::settings::RgbColor::default_accent();
    let name_exists = !dialog.name.trim().is_empty() && name_already_exists(dialog, services);
    let action = form_dialog(
        ctx,
        FormDialogConfig {
            id: "entity-dialog",
            title: dialog.title(),
            save_label: dialog.save_label(),
            save_enabled,
            disabled_reason,
            accent,
            tokens,
        },
        |ui| {
            let field_label = match dialog.kind {
                CapabilityTab::Attributes => "Attribute name",
                CapabilityTab::Competencies => "Competency name",
            };
            let err = dialog.error.as_deref();
            form_field(ui, field_label, true, None, err, tokens, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut dialog.name)
                        .hint_text("Required")
                        .desired_width(f32::INFINITY),
                )
            });

            if name_exists {
                ui.label(
                    egui::RichText::new(
                        "A record with this name already exists. Saving creates a separate record.",
                    )
                    .small()
                    .color(tokens.warning),
                );
                ui.add_space(4.0);
            }

            form_field(ui, "Description", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut dialog.description)
                        .hint_text("Optional")
                        .desired_width(f32::INFINITY)
                        .desired_rows(4),
                )
            });

            if dialog.kind == CapabilityTab::Competencies {
                choice_field(
                    ui,
                    ChoiceFieldConfig {
                        id_salt: "competency_dialog_status",
                        label: "Status",
                        options: &CompetencyStatus::SELECTABLE,
                        tokens,
                    },
                    &mut dialog.status,
                    CompetencyStatus::label,
                    |s| match s {
                        CompetencyStatus::Active => "Working on this right now.",
                        CompetencyStatus::Maintenance => "Keeping this up without pushing hard.",
                        CompetencyStatus::Dormant => "Set aside for now.",
                        CompetencyStatus::Archived => "Hidden from active lists.",
                    },
                );
            }
        },
    );

    if action == FormDialogAction::Cancel {
        caps.dialog = None;
        return;
    }
    if action != FormDialogAction::Save {
        return;
    }

    let Some(mut dialog) = caps.dialog.take() else {
        return;
    };
    match submit_entity_dialog(services, &dialog) {
        Ok(id) => {
            caps.tab = dialog.kind;
            match dialog.kind {
                CapabilityTab::Attributes => caps.selected_attribute = Some(id),
                CapabilityTab::Competencies => caps.selected_competency = Some(id),
            }
            caps.feedback = Some(Feedback::success(match dialog.kind {
                CapabilityTab::Attributes => "Attribute saved.",
                CapabilityTab::Competencies => "Competency saved.",
            }));
        }
        Err(error) => {
            dialog.error = Some(Feedback::error(&error).message);
            caps.dialog = Some(dialog);
        }
    }
}

fn name_already_exists(dialog: &EntityDialog, services: &ServiceContext<'_>) -> bool {
    match dialog.kind {
        CapabilityTab::Attributes => attribute_service::attribute_name_exists(
            services.db(),
            dialog.name.trim(),
            dialog.entity_id,
        ),
        CapabilityTab::Competencies => competency_service::competency_name_exists(
            services.db(),
            dialog.name.trim(),
            dialog.entity_id,
        ),
    }
    .unwrap_or(false)
}

fn submit_entity_dialog(
    services: &ServiceContext<'_>,
    dialog: &EntityDialog,
) -> Result<EntityId, AppError> {
    let description = if dialog.description.trim().is_empty() {
        None
    } else {
        Some(dialog.description.as_str())
    };
    match (dialog.kind, dialog.entity_id) {
        (CapabilityTab::Attributes, None) => Ok(attribute_service::create_attribute(
            services.db(),
            NewAttribute {
                name: dialog.name.clone(),
                description: description.map(str::to_owned),
            },
            &SystemClock,
        )?
        .id),
        (CapabilityTab::Attributes, Some(id)) => Ok(attribute_service::update_attribute(
            services.db(),
            id,
            UpdateAttribute {
                name: dialog.name.clone(),
                description: description.map(str::to_owned),
            },
            &SystemClock,
        )?
        .id),
        (CapabilityTab::Competencies, None) => Ok(competency_service::create_competency(
            services.db(),
            NewCompetency {
                name: dialog.name.clone(),
                description: description.map(str::to_owned),
                status: dialog.status,
            },
            &SystemClock,
        )?
        .id),
        (CapabilityTab::Competencies, Some(id)) => Ok(competency_service::update_competency(
            services.db(),
            id,
            UpdateCompetency {
                name: dialog.name.clone(),
                description: description.map(str::to_owned),
                status: dialog.status,
            },
            &SystemClock,
        )?
        .id),
    }
}

fn open_link_dialog(
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    attribute: &crate::domain::attribute::Attribute,
) {
    let candidates = match competency_service::list_competencies(
        services.db(),
        CompetencyFilter {
            status: StatusFilter::All,
            search: String::new(),
            attribute_ids: Vec::new(),
        },
        CompetencySort::Name,
    ) {
        Ok(candidates) => candidates,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    let detail = match attribute_service::get_attribute(services.db(), attribute.id) {
        Ok(detail) => detail,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    caps.link_dialog = Some(LinkDialog {
        attribute_id: attribute.id,
        attribute_name: attribute.name.clone(),
        selected: detail
            .competencies
            .iter()
            .map(|competency| competency.id)
            .collect(),
        candidates: candidates
            .into_iter()
            .map(|competency| LinkCandidate {
                id: competency.id,
                name: competency.name,
                archived: competency.status.is_archived(),
            })
            .collect(),
        error: None,
    });
}

fn render_link_dialog(
    ctx: &egui::Context,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = caps.link_dialog.as_mut() else {
        return;
    };
    let mut save = false;
    let mut cancel = false;

    egui::Window::new(format!("Competencies in {}", dialog.attribute_name))
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            if dialog.candidates.is_empty() {
                ui.label(
                    egui::RichText::new("Create a competency first, then link it here.")
                        .color(tokens.text_muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        for candidate in &dialog.candidates {
                            let mut checked = dialog.selected.contains(&candidate.id);
                            let label = if candidate.archived {
                                format!("{} (archived)", candidate.name)
                            } else {
                                candidate.name.clone()
                            };
                            if ui.checkbox(&mut checked, label).changed() {
                                if checked {
                                    dialog.selected.insert(candidate.id);
                                } else {
                                    dialog.selected.remove(&candidate.id);
                                }
                            }
                        }
                    });
            }

            if let Some(error) = &dialog.error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(error).color(tokens.danger));
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.button("Save links").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if cancel {
        caps.link_dialog = None;
        return;
    }
    if !save {
        return;
    }

    let Some(mut dialog) = caps.link_dialog.take() else {
        return;
    };
    let ids: Vec<EntityId> = dialog.selected.iter().copied().collect();
    match attribute_service::set_attribute_competencies(
        services.db_mut(),
        dialog.attribute_id,
        &ids,
        &SystemClock,
    ) {
        Ok(()) => {
            caps.feedback = Some(Feedback::success("Competency links updated."));
        }
        Err(error) => {
            dialog.error = Some(Feedback::error(&error).message);
            caps.link_dialog = Some(dialog);
        }
    }
}

fn open_relation_dialog(
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    source_id: EntityId,
    source_name: &str,
) {
    let candidates = match competency_service::list_competencies(
        services.db(),
        CompetencyFilter {
            status: StatusFilter::All,
            search: String::new(),
            attribute_ids: Vec::new(),
        },
        CompetencySort::Name,
    ) {
        Ok(candidates) => candidates,
        Err(error) => {
            caps.feedback = Some(Feedback::error(&error));
            return;
        }
    };
    caps.relation_dialog = Some(RelationDialog {
        source_id,
        source_name: source_name.to_owned(),
        target: None,
        relation_type: CompetencyRelationType::Prerequisite,
        candidates: candidates
            .into_iter()
            .filter(|competency| competency.id != source_id)
            .map(|competency| LinkCandidate {
                id: competency.id,
                name: competency.name,
                archived: competency.status.is_archived(),
            })
            .collect(),
        error: None,
    });
}

fn render_relation_dialog(
    ctx: &egui::Context,
    caps: &mut CapabilitiesUi,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    let Some(dialog) = caps.relation_dialog.as_mut() else {
        return;
    };
    let mut add = false;
    let mut cancel = false;

    egui::Window::new(format!("Add relation for {}", dialog.source_name))
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label("Relation type");
            ui.horizontal_wrapped(|ui| {
                for relation_type in CompetencyRelationType::ALL {
                    ui.radio_value(
                        &mut dialog.relation_type,
                        relation_type,
                        relation_type.label(),
                    );
                }
            });

            ui.add_space(6.0);
            ui.label("Other competency");
            if dialog.candidates.is_empty() {
                ui.label(
                    egui::RichText::new("No other competencies are available.")
                        .color(tokens.text_muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .max_height(280.0)
                    .show(ui, |ui| {
                        for candidate in &dialog.candidates {
                            let label = if candidate.archived {
                                format!("{} (archived)", candidate.name)
                            } else {
                                candidate.name.clone()
                            };
                            ui.radio_value(&mut dialog.target, Some(candidate.id), label);
                        }
                    });
            }

            if let Some(error) = &dialog.error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(error).color(tokens.danger));
            }

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(dialog.target.is_some(), egui::Button::new("Save relation"))
                    .clicked()
                {
                    add = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if cancel {
        caps.relation_dialog = None;
        return;
    }
    if !add {
        return;
    }

    let Some(mut dialog) = caps.relation_dialog.take() else {
        return;
    };
    let Some(target) = dialog.target else {
        dialog.error = Some("Select another competency first.".to_owned());
        caps.relation_dialog = Some(dialog);
        return;
    };
    match competency_service::add_relation(
        services.db(),
        dialog.source_id,
        target,
        dialog.relation_type,
        &SystemClock,
    ) {
        Ok(()) => {
            caps.feedback = Some(Feedback::success("Relation added."));
        }
        Err(error) => {
            dialog.error = Some(Feedback::error(&error).message);
            caps.relation_dialog = Some(dialog);
        }
    }
}

fn status_badge(ui: &mut egui::Ui, label: &str, archived: bool, tokens: ThemeTokens) {
    let color = if archived {
        tokens.warning
    } else {
        tokens.success
    };
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(egui::CornerRadius::same(6))
        .stroke(egui::Stroke::new(1.0, color))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).small().color(color));
        });
}

fn last_assessed_label(competency: &CompetencySummary) -> String {
    competency
        .last_assessed_at_ms
        .map(format_date_utc)
        .unwrap_or_else(|| "Not yet assessed".to_owned())
}

fn labeled_text_edit(ui: &mut egui::Ui, label: &str, value: &mut String, multiline: bool) {
    if multiline {
        ui.add(
            egui::TextEdit::multiline(value)
                .desired_rows(2)
                .hint_text(label),
        );
    } else {
        ui.add(egui::TextEdit::singleline(value).hint_text(label));
    }
}

fn render_competency_cross_links(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    competency_id: EntityId,
    tokens: ThemeTokens,
) {
    ui.separator();
    ui.add_space(8.0);
    ui.label(egui::RichText::new("Supporting knowledge & practical work").strong());
    ui.add_space(4.0);

    let knowledge = knowledge_service::list_knowledge_for_competency(services.db(), competency_id)
        .unwrap_or_default();
    ui.label(egui::RichText::new("Knowledge").small().strong());
    if knowledge.is_empty() {
        ui.label(
            egui::RichText::new(
                "No linked knowledge items. Link subjects or resources from the Knowledge page.",
            )
            .small()
            .color(tokens.text_muted),
        );
    } else {
        for item in &knowledge {
            if ui
                .add(
                    egui::Button::new(format!("{} ({})", item.title, item.kind.label()))
                        .frame(false),
                )
                .clicked()
            {
                caps.pending_nav = Some(CapabilityNavTarget::Knowledge(item.id));
            }
        }
    }

    ui.add_space(6.0);
    let techniques = technique_service::list_techniques(
        services.db(),
        &TechniqueFilter {
            competency_ids: vec![competency_id],
            ..Default::default()
        },
        TechniqueSort::Name,
    )
    .unwrap_or_default();
    ui.label(egui::RichText::new("Techniques").small().strong());
    if techniques.is_empty() {
        ui.label(
            egui::RichText::new("No linked techniques.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for t in &techniques {
            if ui
                .add(egui::Button::new(format!("{} ({})", t.name, t.status.label())).frame(false))
                .clicked()
            {
                caps.pending_nav = Some(CapabilityNavTarget::Technique(t.id));
            }
        }
    }

    ui.add_space(6.0);
    let objectives =
        objective_service::list_objectives_for_competency(services.db(), competency_id)
            .unwrap_or_default();
    ui.label(egui::RichText::new("Objectives").small().strong());
    if objectives.is_empty() {
        ui.label(
            egui::RichText::new("No linked objectives.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for o in &objectives {
            if ui
                .add(egui::Button::new(format!("{} ({})", o.title, o.status.label())).frame(false))
                .clicked()
            {
                caps.pending_nav = Some(CapabilityNavTarget::Objective(o.id));
            }
        }
    }

    ui.add_space(6.0);
    let projects = project_service::list_projects_for_competency(services.db(), competency_id)
        .unwrap_or_default();
    ui.label(egui::RichText::new("Projects").small().strong());
    if projects.is_empty() {
        ui.label(
            egui::RichText::new("No linked projects.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        for p in &projects {
            if crate::ui::components::teaching::connection_chip(
                ui,
                &format!("{} ({})", p.title, p.status.label()),
                tokens,
            ) {
                caps.pending_nav = Some(CapabilityNavTarget::Project(p.id));
            }
        }
    }

    ui.add_space(6.0);
    let reviews =
        crate::services::review_service::list_reviews_for_competency(services.db(), competency_id)
            .unwrap_or_default();
    ui.label(egui::RichText::new("Reviews").small().strong());
    if reviews.is_empty() {
        ui.label(
            egui::RichText::new("No linked reviews.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            for r in &reviews {
                if crate::ui::components::teaching::connection_chip(ui, &r.title, tokens) {
                    caps.pending_nav = Some(CapabilityNavTarget::Review(r.id));
                }
            }
        });
    }

    ui.add_space(6.0);
    let sessions = crate::services::engagement_service::list_sessions_for_competency(
        services.db(),
        competency_id,
    )
    .unwrap_or_default();
    ui.label(egui::RichText::new("Engagement sessions").small().strong());
    if sessions.is_empty() {
        ui.label(
            egui::RichText::new("No linked engagement sessions.")
                .small()
                .color(tokens.text_muted),
        );
    } else {
        ui.horizontal_wrapped(|ui| {
            for s in &sessions {
                if crate::ui::components::teaching::connection_chip(ui, &s.task_label, tokens) {
                    caps.pending_nav = Some(CapabilityNavTarget::Engagement);
                }
            }
        });
    }
}

fn render_competency_completeness_record(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    detail: &CompetencyDetail,
    tokens: ThemeTokens,
) {
    let has_attribute = !detail.attributes.is_empty();
    let has_rubric = RubricDefinition::parse_json(&detail.competency.rubric_json)
        .map(|r| !r.criteria.is_empty())
        .unwrap_or(false);
    let has_assessment = !caps.assessment_panel.assessments.is_empty();
    let has_evidence = !caps.assessment_panel.evidence.is_empty();

    egui::Frame::new()
        .fill(tokens.surface)
        .stroke(egui::Stroke::new(1.0, tokens.border_subtle))
        .corner_radius(egui::CornerRadius::same(crate::ui::theme::Radii::MD))
        .inner_margin(egui::Margin::same(crate::ui::theme::Spacing::SM as i8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let items: [(&str, bool, Option<CompetencyDetailTab>); 4] = [
                    ("Attribute", has_attribute, None),
                    (
                        "What good looks like",
                        has_rubric,
                        Some(CompetencyDetailTab::Rubric),
                    ),
                    (
                        "Assessments",
                        has_assessment,
                        Some(CompetencyDetailTab::Assessments),
                    ),
                    ("Proof", has_evidence, Some(CompetencyDetailTab::Evidence)),
                ];
                for (label, present, target_tab) in items {
                    if present {
                        ui.label(
                            egui::RichText::new(format!("{label}: Set"))
                                .small()
                                .color(tokens.text_muted),
                        );
                    } else if let Some(tab) = target_tab {
                        if ui.small_button(format!("Add {label}")).clicked() {
                            caps.assessment_panel.tool_tab = tab;
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(format!("{label}: None"))
                                .small()
                                .color(tokens.text_muted),
                        );
                    }
                }
            });
        });
}

fn refresh_assessment_panel_data(
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    competency_id: EntityId,
) {
    caps.assessment_panel.loaded_for = Some(competency_id);
    caps.assessment_panel.assessments =
        assessment_service::list_assessments(services.db(), competency_id, true)
            .unwrap_or_default();
    caps.assessment_panel.evidence =
        evidence_service::list_evidence(services.db()).unwrap_or_default();
}

fn render_rubric_editor(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    competency: &crate::domain::competency::Competency,
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new("Assessment rubric (optional)").strong());
    ui.label(
        egui::RichText::new(
            "Define the criteria you evaluate this competency against. Historical assessments preserve a snapshot of the rubric used at the time.",
        )
        .small()
        .color(tokens.text_muted),
    );
    ui.add_space(6.0);

    if let Some(err) = &caps.assessment_panel.rubric.error {
        ui.colored_label(tokens.danger, err);
        ui.add_space(4.0);
    }

    let archived = competency.is_archived();
    ui.add_enabled_ui(!archived, |ui| {
        if caps.assessment_panel.rubric.criteria.is_empty() {
            ui.label(
                egui::RichText::new("No criteria defined yet. Add your first criterion below.")
                    .color(tokens.text_muted),
            );
        } else {
            let len = caps.assessment_panel.rubric.criteria.len();
            let mut move_up: Option<usize> = None;
            let mut move_down: Option<usize> = None;
            let mut remove_idx: Option<usize> = None;

            for (idx, criterion) in caps.assessment_panel.rubric.criteria.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("Criterion {}", idx + 1));
                        if idx > 0 && ui.small_button("Move up").clicked() {
                            move_up = Some(idx);
                        }
                        if idx + 1 < len && ui.small_button("Move down").clicked() {
                            move_down = Some(idx);
                        }
                        if ui.small_button("Remove").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                    ui.horizontal(|ui| {
                        let lbl = ui.label("Name");
                        ui.add(
                            egui::TextEdit::singleline(&mut criterion.name)
                                .hint_text("Criterion name (required)"),
                        )
                        .labelled_by(lbl.id);
                    });
                    ui.horizontal(|ui| {
                        let lbl = ui.label("Guidance");
                        ui.add(
                            egui::TextEdit::singleline(&mut criterion.description)
                                .hint_text("Optional evaluation notes"),
                        )
                        .labelled_by(lbl.id);
                    });
                    if caps.assessment_panel.rubric.show_advanced {
                        ui.horizontal(|ui| {
                            let lbl = ui.label("Weight");
                            ui.add(
                                egui::TextEdit::singleline(&mut criterion.weight)
                                    .hint_text("Optional positive integer")
                                    .desired_width(120.0),
                            )
                            .labelled_by(lbl.id);
                        });
                    }
                });
                ui.add_space(4.0);
            }

            if let Some(i) = move_up {
                caps.assessment_panel.rubric.criteria.swap(i, i - 1);
            } else if let Some(i) = move_down {
                caps.assessment_panel.rubric.criteria.swap(i, i + 1);
            } else if let Some(i) = remove_idx {
                caps.assessment_panel.rubric.criteria.remove(i);
            }
        }

        ui.add_space(6.0);
        ui.checkbox(
            &mut caps.assessment_panel.rubric.show_advanced,
            "Show optional criterion weights",
        );

        ui.add_space(6.0);
        ui.group(|ui| {
            ui.label(egui::RichText::new("New criterion").strong());
            ui.horizontal(|ui| {
                let lbl = ui.label("New criterion name");
                ui.add(
                    egui::TextEdit::singleline(&mut caps.assessment_panel.rubric.new_name)
                        .hint_text("e.g. Clarity of explanation"),
                )
                .labelled_by(lbl.id);
            });
            ui.horizontal(|ui| {
                let lbl = ui.label("New criterion guidance");
                ui.add(
                    egui::TextEdit::singleline(&mut caps.assessment_panel.rubric.new_description)
                        .hint_text("Optional evaluation guidance"),
                )
                .labelled_by(lbl.id);
            });
            if caps.assessment_panel.rubric.show_advanced {
                ui.horizontal(|ui| {
                    let lbl = ui.label("New criterion weight");
                    ui.add(
                        egui::TextEdit::singleline(&mut caps.assessment_panel.rubric.new_weight)
                            .hint_text("Optional positive integer")
                            .desired_width(120.0),
                    )
                    .labelled_by(lbl.id);
                });
            }
            if ui.button("Add criterion").clicked() {
                let name = caps.assessment_panel.rubric.new_name.trim().to_owned();
                if name.is_empty() {
                    caps.assessment_panel.rubric.error =
                        Some("Criterion name is required.".to_owned());
                } else {
                    caps.assessment_panel.rubric.error = None;
                    caps.assessment_panel
                        .rubric
                        .criteria
                        .push(RubricCriterionDraft {
                            id: new_entity_id(),
                            name,
                            description: caps
                                .assessment_panel
                                .rubric
                                .new_description
                                .trim()
                                .to_owned(),
                            weight: caps.assessment_panel.rubric.new_weight.trim().to_owned(),
                        });
                    caps.assessment_panel.rubric.new_name.clear();
                    caps.assessment_panel.rubric.new_description.clear();
                    caps.assessment_panel.rubric.new_weight.clear();
                }
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Save rubric").clicked() {
                match caps.assessment_panel.rubric.to_definition() {
                    Ok(def) => {
                        match competency_service::update_competency_rubric_definition(
                            services.db(),
                            competency.id,
                            &def,
                            &SystemClock,
                        ) {
                            Ok(updated) => {
                                caps.assessment_panel
                                    .rubric
                                    .reset_from_json(competency.id, &updated.rubric_json);
                                caps.feedback = Some(Feedback::success("Rubric saved."));
                            }
                            Err(err) => {
                                let msg = Feedback::error(&err).message;
                                caps.assessment_panel.rubric.error = Some(msg.clone());
                                caps.feedback = Some(Feedback::error(&err));
                            }
                        }
                    }
                    Err(msg) => {
                        caps.assessment_panel.rubric.error = Some(msg);
                    }
                }
            }
            if ui.button("Cancel rubric changes").clicked() {
                caps.assessment_panel
                    .rubric
                    .reset_from_json(competency.id, &competency.rubric_json);
            }
        });
    });
}

fn render_record_assessment_tab(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    competency: &crate::domain::competency::Competency,
    tokens: ThemeTokens,
) {
    ui.label(egui::RichText::new(format!("Assess: {}", competency.name)).strong());
    ui.label(
        egui::RichText::new(
            "Initial estimates are tentative starting points and never set your demonstrated level. Demonstrated assessments establish your current level.",
        )
        .small()
        .color(tokens.text_muted),
    );
    ui.add_space(6.0);

    if let Ok(rubric) = RubricDefinition::parse_json(&competency.rubric_json)
        && !rubric.criteria.is_empty()
    {
        ui.group(|ui| {
            ui.label(
                egui::RichText::new("Current rubric criteria")
                    .small()
                    .strong(),
            );
            for c in &rubric.criteria {
                let desc = c.description.as_deref().unwrap_or("");
                let weight = c.weight.map(|w| format!(" [w:{w}]")).unwrap_or_default();
                if desc.is_empty() {
                    ui.label(egui::RichText::new(format!("• {}{}", c.name, weight)).small());
                } else {
                    ui.label(
                        egui::RichText::new(format!("• {}{} — {}", c.name, weight, desc)).small(),
                    );
                }
            }
        });
        ui.add_space(6.0);
    }

    if let Some(err) = &caps.assessment_panel.draft_error {
        ui.colored_label(tokens.danger, err);
        ui.add_space(4.0);
    }

    choice_field(
        ui,
        ChoiceFieldConfig {
            id_salt: "assessment-kind",
            label: "Kind",
            options: &[AssessmentKind::Demonstrated, AssessmentKind::Estimate],
            tokens,
        },
        &mut caps.assessment_panel.draft.kind,
        |k| match k {
            AssessmentKind::Demonstrated => crate::ui::labels::SHOWN_IN_PRACTICE,
            AssessmentKind::Estimate => crate::ui::labels::FIRST_GUESS,
        },
        |k| match k {
            AssessmentKind::Demonstrated => {
                "An evidence-backed evaluation that sets your current level."
            }
            AssessmentKind::Estimate => {
                "A tentative starting guess; never sets your demonstrated level."
            }
        },
    );

    ui.label(egui::RichText::new("Level *").strong());
    for lvl in 1..=5u8 {
        let label = CompetencyLevel::new(lvl)
            .map(|l| format!("{lvl} - {}", l.label()))
            .unwrap_or_else(|_| lvl.to_string());
        ui.radio_value(&mut caps.assessment_panel.draft.level_awarded, lvl, label);
    }
    ui.add_space(6.0);

    if caps
        .assessment_panel
        .draft
        .assessed_date_ymd
        .trim()
        .is_empty()
    {
        caps.assessment_panel.draft.assessed_date_ymd =
            chrono::Local::now().format("%Y-%m-%d").to_string();
    }
    date_field(
        ui,
        "Date",
        &mut caps.assessment_panel.draft.assessed_date_ymd,
        None,
        caps.assessment_panel.draft_error.as_deref(),
        tokens,
    );

    more_details(ui, "assessment-more-details", false, |ui| {
        form_field(ui, "Assessment type", false, None, None, tokens, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut caps.assessment_panel.draft.assessment_type)
                    .hint_text("e.g. Recorded explanation"),
            )
        });
        form_field(
            ui,
            "Confidence (1-5, optional)",
            false,
            Some("How sure you are of this rating (1 = guess, 5 = very sure)"),
            None,
            tokens,
            |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut caps.assessment_panel.draft.confidence)
                        .hint_text("1-5 or blank")
                        .desired_width(100.0),
                )
            },
        );
        form_field(ui, "Summary", false, None, None, tokens, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut caps.assessment_panel.draft.summary)
                    .desired_rows(2)
                    .hint_text("Context, strengths, and gaps observed"),
            )
        });
    });

    if competency.is_archived() {
        ui.checkbox(
            &mut caps.assessment_panel.draft.confirm_archived_competency,
            "Confirm recording a historical assessment for this archived competency",
        );
    }

    if ui.button("Save assessment").clicked() {
        caps.assessment_panel.draft_error = None;
        let assessed_at_ms =
            match parse_strict_ymd_or_today(&caps.assessment_panel.draft.assessed_date_ymd) {
                Ok(ms) => ms,
                Err(msg) => {
                    caps.assessment_panel.draft_error = Some(msg.clone());
                    caps.feedback = Some(Feedback::warning(msg));
                    return;
                }
            };
        let confidence =
            match parse_strict_optional_confidence(&caps.assessment_panel.draft.confidence) {
                Ok(c) => c,
                Err(msg) => {
                    caps.assessment_panel.draft_error = Some(msg.clone());
                    caps.feedback = Some(Feedback::warning(msg));
                    return;
                }
            };
        let draft = AssessmentDraft {
            competency_id: competency.id,
            kind: caps.assessment_panel.draft.kind,
            assessment_type: caps.assessment_panel.draft.assessment_type.clone(),
            assessed_at_ms,
            level_awarded: caps.assessment_panel.draft.level_awarded,
            confidence,
            summary: Some(caps.assessment_panel.draft.summary.clone())
                .filter(|s| !s.trim().is_empty()),
            rubric_snapshot_json: String::new(),
            confirm_archived_competency: caps.assessment_panel.draft.confirm_archived_competency,
        };
        let draft_kind = draft.kind;
        let result = if caps.assessment_panel.draft.attach_evidence_ids.is_empty() {
            match draft_kind {
                AssessmentKind::Estimate => {
                    assessment_service::record_estimate(services.db(), draft, &SystemClock)
                }
                AssessmentKind::Demonstrated => assessment_service::record_demonstrated_assessment(
                    services.db(),
                    draft,
                    &SystemClock,
                ),
            }
        } else {
            assessment_service::record_assessment_with_evidence(
                services.db(),
                draft,
                draft_kind,
                &caps.assessment_panel.draft.attach_evidence_ids,
                None,
                &SystemClock,
            )
        };
        match result {
            Ok(_) => {
                caps.assessment_panel.draft.summary.clear();
                caps.assessment_panel.draft.confidence.clear();
                caps.assessment_panel.draft.attach_evidence_ids.clear();
                caps.feedback = Some(Feedback::success("Assessment recorded."));
                refresh_assessment_panel_data(caps, services, competency.id);
            }
            Err(error) => {
                let err_fb = Feedback::error(&error);
                caps.assessment_panel.draft_error = Some(err_fb.message.clone());
                caps.feedback = Some(err_fb);
            }
        }
    }
}

fn render_assessment_history_tab(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    competency: &crate::domain::competency::Competency,
    tokens: ThemeTokens,
) {
    if ui.button("Refresh assessments").clicked() {
        refresh_assessment_panel_data(caps, services, competency.id);
    }
    if caps.assessment_panel.assessments.is_empty() {
        ui.label(
            egui::RichText::new("No assessments recorded for this competency yet.")
                .color(tokens.text_muted),
        );
        return;
    }

    for assessment in caps.assessment_panel.assessments.clone() {
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} · level {} · {}",
                        assessment.kind.label(),
                        assessment.level_awarded.get(),
                        super::feedback::format_date_utc(assessment.assessed_at_ms)
                    ))
                    .strong(),
                );
                if assessment.is_voided {
                    ui.label(egui::RichText::new("Voided").color(tokens.warning));
                }
            });
            ui.label(format!("Type: {}", assessment.assessment_type));
            if let Some(conf) = assessment.confidence {
                ui.label(
                    egui::RichText::new(format!("Confidence: {}/5", conf.get()))
                        .small()
                        .color(tokens.text_muted),
                );
            }
            if let Some(summary) = &assessment.summary {
                ui.label(summary);
            }
            if let Ok(snapshot) = RubricDefinition::parse_json(&assessment.rubric_snapshot_json)
                && !snapshot.criteria.is_empty()
            {
                ui.label(
                    egui::RichText::new("Rubric snapshot at assessment time:")
                        .small()
                        .strong(),
                );
                for c in &snapshot.criteria {
                    let desc = c.description.as_deref().unwrap_or("");
                    if desc.is_empty() {
                        ui.label(egui::RichText::new(format!("• {}", c.name)).small());
                    } else {
                        ui.label(egui::RichText::new(format!("• {} — {}", c.name, desc)).small());
                    }
                }
            }
            if let Some(reason) = &assessment.void_reason {
                ui.label(
                    egui::RichText::new(format!("Void reason: {reason}"))
                        .small()
                        .color(tokens.text_muted),
                );
            }
            if !assessment.is_voided {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Void reason");
                    labeled_text_edit(
                        ui,
                        "Void reason",
                        &mut caps.assessment_panel.void_reason,
                        false,
                    );
                    if ui.button("Void assessment").clicked() {
                        match assessment_service::void_assessment(
                            services.db(),
                            assessment.id,
                            &caps.assessment_panel.void_reason,
                            &SystemClock,
                        ) {
                            Ok(_) => {
                                caps.assessment_panel.void_reason.clear();
                                caps.feedback = Some(Feedback::success("Assessment voided."));
                                refresh_assessment_panel_data(caps, services, competency.id);
                            }
                            Err(error) => caps.feedback = Some(Feedback::error(&error)),
                        }
                    }
                });
            }

            let linked =
                assessment_service::list_evidence_for_assessment(services.db(), assessment.id)
                    .unwrap_or_default();
            if linked.is_empty() {
                ui.label(
                    egui::RichText::new("No evidence linked.")
                        .small()
                        .color(tokens.text_muted),
                );
            } else {
                for ev in &linked {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Evidence: {}", ev.title));
                        if ui.small_button("Unlink").clicked() {
                            match assessment_service::unlink_evidence(
                                services.db(),
                                assessment.id,
                                ev.id,
                            ) {
                                Ok(()) => {
                                    caps.feedback = Some(Feedback::success("Evidence unlinked."));
                                    refresh_assessment_panel_data(caps, services, competency.id);
                                }
                                Err(error) => caps.feedback = Some(Feedback::error(&error)),
                            }
                        }
                    });
                }
            }
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt(format!("evidence-for-{}", assessment.id))
                    .selected_text(
                        caps.assessment_panel
                            .selected_evidence_id
                            .and_then(|id| {
                                caps.assessment_panel.evidence.iter().find(|e| e.id == id)
                            })
                            .map(|e| e.title.as_str())
                            .unwrap_or("Select evidence"),
                    )
                    .show_ui(ui, |ui| {
                        for ev in &caps.assessment_panel.evidence {
                            ui.selectable_value(
                                &mut caps.assessment_panel.selected_evidence_id,
                                Some(ev.id),
                                &ev.title,
                            );
                        }
                    });
                if ui.button("Link evidence").clicked()
                    && let Some(evidence_id) = caps.assessment_panel.selected_evidence_id
                {
                    match assessment_service::link_evidence(
                        services.db(),
                        assessment.id,
                        evidence_id,
                    ) {
                        Ok(()) => {
                            caps.feedback = Some(Feedback::success("Evidence linked."));
                            refresh_assessment_panel_data(caps, services, competency.id);
                        }
                        Err(error) => caps.feedback = Some(Feedback::error(&error)),
                    }
                }
            });
        });
        ui.add_space(6.0);
    }
}

fn render_evidence_tab(
    ui: &mut egui::Ui,
    caps: &mut CapabilitiesUi,
    services: &ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(
                if caps.assessment_panel.evidence_draft.editing_id.is_some() {
                    "Edit evidence"
                } else {
                    "Add evidence"
                },
            )
            .strong(),
        );
        if caps.assessment_panel.evidence_draft.editing_id.is_some()
            && ui.button("Cancel edit").clicked()
        {
            caps.assessment_panel.evidence_draft = EvidenceDraftUi::default();
        }
    });
    form_field(ui, "Title", true, None, None, tokens, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut caps.assessment_panel.evidence_draft.title)
                .hint_text("Evidence title (required)")
                .desired_width(f32::INFINITY),
        )
    });
    choice_field(
        ui,
        ChoiceFieldConfig {
            id_salt: "evidence-tab-type",
            label: "Type",
            options: &EvidenceType::ALL,
            tokens,
        },
        &mut caps.assessment_panel.evidence_draft.evidence_type,
        EvidenceType::label,
        |t| match t {
            EvidenceType::Text => "A written excerpt, note, or reflection.",
            EvidenceType::File => "A file stored on this device.",
            EvidenceType::Link => "A web address pointing to your work.",
            EvidenceType::Measurement => "A score, timing, or test result.",
            EvidenceType::Feedback => "Notes or review from another person.",
            EvidenceType::Other => "Any other observable proof.",
        },
    );

    let ev_type = caps.assessment_panel.evidence_draft.evidence_type;
    match ev_type {
        EvidenceType::File => {
            file_picker_field(
                ui,
                "Local file",
                &mut caps.assessment_panel.evidence_draft.local_file_path,
                None,
                tokens,
            );
        }
        EvidenceType::Link => {
            form_field(ui, "Source link", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::singleline(
                        &mut caps.assessment_panel.evidence_draft.external_uri,
                    )
                    .hint_text("https://...")
                    .desired_width(f32::INFINITY),
                )
            });
        }
        _ => {
            form_field(ui, "Text content", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(
                        &mut caps.assessment_panel.evidence_draft.text_content,
                    )
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Optional text excerpt or measurement"),
                )
            });
        }
    }

    let has_more = !caps
        .assessment_panel
        .evidence_draft
        .description
        .trim()
        .is_empty()
        || (ev_type != EvidenceType::File
            && !caps
                .assessment_panel
                .evidence_draft
                .local_file_path
                .trim()
                .is_empty())
        || (ev_type != EvidenceType::Link
            && !caps
                .assessment_panel
                .evidence_draft
                .external_uri
                .trim()
                .is_empty())
        || (matches!(ev_type, EvidenceType::File | EvidenceType::Link)
            && !caps
                .assessment_panel
                .evidence_draft
                .text_content
                .trim()
                .is_empty());

    more_details(ui, "evidence-tab-more", has_more, |ui| {
        form_field(ui, "Description", false, None, None, tokens, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut caps.assessment_panel.evidence_draft.description)
                    .hint_text("Optional summary of this evidence")
                    .desired_width(f32::INFINITY),
            )
        });
        if ev_type != EvidenceType::Link {
            form_field(ui, "Source link", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::singleline(
                        &mut caps.assessment_panel.evidence_draft.external_uri,
                    )
                    .hint_text("https://...")
                    .desired_width(f32::INFINITY),
                )
            });
        }
        if ev_type != EvidenceType::File {
            file_picker_field(
                ui,
                "Local file",
                &mut caps.assessment_panel.evidence_draft.local_file_path,
                None,
                tokens,
            );
        }
        if matches!(ev_type, EvidenceType::File | EvidenceType::Link) {
            form_field(ui, "Text content", false, None, None, tokens, |ui| {
                ui.add(
                    egui::TextEdit::multiline(
                        &mut caps.assessment_panel.evidence_draft.text_content,
                    )
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Optional text excerpt"),
                )
            });
        }
    });

    let save_label = if caps.assessment_panel.evidence_draft.editing_id.is_some() {
        "Save evidence changes"
    } else {
        "Save evidence"
    };
    if ui.button(save_label).clicked() {
        let d = &caps.assessment_panel.evidence_draft;
        let result = if let Some(id) = d.editing_id {
            evidence_service::update_evidence(
                services.db(),
                id,
                UpdateEvidence {
                    title: d.title.clone(),
                    evidence_type: d.evidence_type,
                    description: Some(d.description.clone()).filter(|s| !s.trim().is_empty()),
                    text_content: Some(d.text_content.clone()).filter(|s| !s.trim().is_empty()),
                    external_uri: Some(d.external_uri.clone()).filter(|s| !s.trim().is_empty()),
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
                    description: Some(d.description.clone()).filter(|s| !s.trim().is_empty()),
                    text_content: Some(d.text_content.clone()).filter(|s| !s.trim().is_empty()),
                    external_uri: Some(d.external_uri.clone()).filter(|s| !s.trim().is_empty()),
                    local_file_path: Some(d.local_file_path.clone())
                        .filter(|s| !s.trim().is_empty()),
                    captured_at_ms: None,
                },
                &SystemClock,
            )
        };
        match result {
            Ok(outcome) => {
                let mut msg = if caps.assessment_panel.evidence_draft.editing_id.is_some() {
                    "Evidence updated.".to_owned()
                } else {
                    "Evidence saved.".to_owned()
                };
                if let Some(w) = outcome.warnings.first() {
                    msg.push(' ');
                    msg.push_str(w);
                }
                caps.feedback = Some(Feedback::success(msg));
                caps.assessment_panel.evidence =
                    evidence_service::list_evidence(services.db()).unwrap_or_default();
                caps.assessment_panel.selected_evidence_id = Some(outcome.value.id);
                caps.assessment_panel.evidence_draft = EvidenceDraftUi::default();
            }
            Err(error) => caps.feedback = Some(Feedback::error(&error)),
        }
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(egui::RichText::new("Existing evidence").strong());
    if caps.assessment_panel.evidence.is_empty() {
        ui.label(egui::RichText::new("No evidence records yet.").color(tokens.text_muted));
    } else {
        for ev in caps.assessment_panel.evidence.clone() {
            let linked_ids = evidence_service::list_linked_assessment_ids(services.db(), ev.id)
                .unwrap_or_default();
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(&ev.title).strong());
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · linked to {} assessment(s)",
                            ev.evidence_type.label(),
                            linked_ids.len()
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
                        caps.assessment_panel.evidence_draft = EvidenceDraftUi {
                            editing_id: Some(ev.id),
                            title: ev.title.clone(),
                            evidence_type: ev.evidence_type,
                            description: ev.description.clone().unwrap_or_default(),
                            text_content: ev.text_content.clone().unwrap_or_default(),
                            external_uri: ev.external_uri.clone().unwrap_or_default(),
                            local_file_path: ev.local_file_path.clone().unwrap_or_default(),
                        };
                    }
                    if linked_ids.is_empty() {
                        if ui.button("Delete").clicked() {
                            match evidence_service::delete_evidence(services.db(), ev.id) {
                                Ok(()) => {
                                    caps.feedback = Some(Feedback::success("Evidence deleted."));
                                    caps.assessment_panel.evidence =
                                        evidence_service::list_evidence(services.db())
                                            .unwrap_or_default();
                                }
                                Err(err) => caps.feedback = Some(Feedback::error(&err)),
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Unlink from assessments before deleting")
                                .small()
                                .color(tokens.text_muted),
                        );
                    }
                });
            });
            ui.add_space(4.0);
        }
    }
}

fn parse_strict_ymd_or_today(value: &str) -> Result<i64, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(SystemClock.now_ms());
    }
    parse_ymd_to_ms(trimmed).ok_or_else(|| {
        "Assessed date must be in YYYY-MM-DD format (or left blank for today).".to_owned()
    })
}

fn parse_strict_optional_confidence(value: &str) -> Result<Option<u8>, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = trimmed
        .parse::<u8>()
        .map_err(|_| "Confidence must be a whole number from 1 to 5.".to_owned())?;
    if !(1..=5).contains(&parsed) {
        return Err("Confidence must be between 1 and 5.".to_owned());
    }
    Ok(Some(parsed))
}

fn parse_ymd_to_ms(value: &str) -> Option<i64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let date = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
    let dt = date.and_hms_opt(0, 0, 0)?;
    Some(dt.and_utc().timestamp_millis())
}

fn last_assessed_competency_label(detail: &CompetencyDetail) -> String {
    detail
        .last_assessed_at_ms
        .map(format_date_utc)
        .unwrap_or_else(|| "Not yet assessed".to_owned())
}

pub fn format_date_utc(timestamp_ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(timestamp_ms)
        .map(|instant| instant.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "Unknown date".to_owned())
}

fn report<T>(caps: &mut CapabilitiesUi, result: Result<T, AppError>, success_message: &str) {
    match result {
        Ok(_) => caps.feedback = Some(Feedback::success(success_message)),
        Err(error) => caps.feedback = Some(Feedback::error(&error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_start_on_the_attribute_tab() {
        let caps = CapabilitiesUi::default();
        assert_eq!(caps.tab, CapabilityTab::Attributes);
        assert_eq!(CapabilityTab::ALL.len(), 2);
        assert_eq!(CapabilityTab::Attributes.label(), "Attributes");
        assert_eq!(CapabilityTab::Competencies.label(), "Competencies");
        assert!(caps.selected_attribute.is_none());
        assert!(caps.feedback.is_none());
    }

    #[test]
    fn new_attribute_dialog_starts_blank_and_unarchived() {
        let dialog = EntityDialog::new_attribute();
        assert_eq!(dialog.title(), "New attribute");
        assert_eq!(dialog.save_label(), "Save attribute");
        assert!(dialog.name.is_empty());
        assert!(dialog.description.is_empty());
        assert_eq!(dialog.status, CompetencyStatus::Active);
        assert!(dialog.entity_id.is_none());
    }

    #[test]
    fn edit_competency_dialog_preserves_current_status() {
        let competency = crate::domain::competency::Competency {
            id: EntityId::from_u128(1),
            name: "Writing".to_owned(),
            description: Some("Essays".to_owned()),
            status: CompetencyStatus::Maintenance,
            rubric_json: crate::domain::competency::DEFAULT_RUBRIC_JSON.to_owned(),
            created_at_ms: 0,
            updated_at_ms: 0,
            archived_at_ms: None,
        };
        let dialog = EntityDialog::edit_competency(&competency);
        assert_eq!(dialog.title(), "Edit competency");
        assert_eq!(dialog.status, CompetencyStatus::Maintenance);
        assert_eq!(dialog.description, "Essays");
    }

    #[test]
    fn dates_render_in_utc_or_fall_back_safely() {
        assert_eq!(format_date_utc(0), "1970-01-01");
        assert_eq!(format_date_utc(i64::MIN), "Unknown date");
    }

    #[test]
    fn feedback_error_includes_actionable_detail() {
        let error = AppError::Validation(crate::errors::ValidationError::Required {
            field: "attribute name",
        });
        let feedback = Feedback::error(&error);
        assert_eq!(feedback.tone, FeedbackTone::Error);
        assert!(feedback.message.contains("attribute name"));
        assert_eq!(Feedback::success("done").tone, FeedbackTone::Success);
    }

    #[test]
    fn only_non_default_filters_are_treated_as_active() {
        assert!(!attribute_filter_is_active(&AttributeFilter::default()));
        assert!(attribute_filter_is_active(&AttributeFilter {
            status: StatusFilter::Archived,
            search: String::new(),
        }));
        assert!(attribute_filter_is_active(&AttributeFilter {
            status: StatusFilter::Active,
            search: "  craft ".to_owned(),
        }));

        assert!(!competency_filter_is_active(&CompetencyFilter::default()));
        assert!(competency_filter_is_active(&CompetencyFilter {
            status: StatusFilter::All,
            ..CompetencyFilter::default()
        }));
        assert!(competency_filter_is_active(&CompetencyFilter {
            search: "focus".to_owned(),
            ..CompetencyFilter::default()
        }));
        assert!(competency_filter_is_active(&CompetencyFilter {
            attribute_ids: vec![EntityId::from_u128(1)],
            ..CompetencyFilter::default()
        }));
    }
}

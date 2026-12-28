use rusqlite::Connection;

use crate::domain::competency::{CompetencyFilter, CompetencySort, CompetencySummary};
use crate::domain::enums::StatusFilter;
use crate::domain::ids::EntityId;
use crate::domain::technique::TechniqueFilter;
use crate::errors::AppError;
use crate::services::{
    assessment_service, competency_service, knowledge_service, objective_service, project_service,
    technique_service,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapNodeKind {
    Attribute,
    Competency,
    Knowledge,
    Technique,
    Project,
    Objective,
    Assessment,
    Evidence,
}

impl MapNodeKind {
    pub const fn column(self) -> usize {
        match self {
            Self::Attribute => 0,
            Self::Competency => 1,
            Self::Knowledge | Self::Technique => 2,
            Self::Project | Self::Objective => 3,
            Self::Assessment | Self::Evidence => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Attribute => "Strength area",
            Self::Competency => "Skill",
            Self::Knowledge => "Knowledge",
            Self::Technique => "Method",
            Self::Project => "Project",
            Self::Objective => "Objective",
            Self::Assessment => "Assessment",
            Self::Evidence => "Proof",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MapNode {
    pub id: EntityId,
    pub kind: MapNodeKind,
    pub title: String,
    pub subtitle: Option<String>,
    pub is_focus: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct MapEdge {
    pub from: EntityId,
    pub to: EntityId,
}

#[derive(Debug, Clone)]
pub struct MapNeighborhood {
    pub focus_id: EntityId,
    pub focus_title: String,
    pub nodes: Vec<MapNode>,
    pub edges: Vec<MapEdge>,
    pub truncated_assessments: usize,
}

pub fn list_focus_skills(
    connection: &Connection,
    show_archived: bool,
) -> Result<Vec<CompetencySummary>, AppError> {
    let status = if show_archived {
        StatusFilter::All
    } else {
        StatusFilter::Active
    };
    competency_service::list_competencies(
        connection,
        CompetencyFilter {
            status,
            ..Default::default()
        },
        CompetencySort::Name,
    )
}

fn default_focus_id(
    connection: &Connection,
    show_archived: bool,
) -> Result<Option<EntityId>, AppError> {
    let status = if show_archived {
        StatusFilter::All
    } else {
        StatusFilter::Active
    };
    let list = competency_service::list_competencies(
        connection,
        CompetencyFilter {
            status,
            ..Default::default()
        },
        CompetencySort::LatestUpdate,
    )?;
    Ok(list.into_iter().next().map(|c| c.id))
}

pub fn build_neighborhood(
    connection: &Connection,
    focus_competency_id: Option<EntityId>,
    depth: u8,
    show_archived: bool,
) -> Result<Option<MapNeighborhood>, AppError> {
    let detail = match focus_competency_id {
        Some(id) => match competency_service::get_competency_detail(connection, id) {
            Ok(found) if show_archived || !found.competency.is_archived() => found,
            Ok(_) | Err(AppError::NotFound { .. }) => {
                let Some(fallback_id) = default_focus_id(connection, show_archived)? else {
                    return Ok(None);
                };
                competency_service::get_competency_detail(connection, fallback_id)?
            }
            Err(err) => return Err(err),
        },
        None => {
            let Some(id) = default_focus_id(connection, show_archived)? else {
                return Ok(None);
            };
            competency_service::get_competency_detail(connection, id)?
        }
    };
    let focus_id = detail.competency.id;
    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    let current_level = assessment_service::get_current_level(connection, focus_id)?;
    nodes.push(MapNode {
        id: detail.competency.id,
        kind: MapNodeKind::Competency,
        title: detail.competency.name.clone(),
        subtitle: Some(current_level.label().to_owned()),
        is_focus: true,
    });

    for attr in &detail.attributes {
        if !show_archived && attr.status.is_archived() {
            continue;
        }
        if !nodes.iter().any(|n| n.id == attr.id) {
            nodes.push(MapNode {
                id: attr.id,
                kind: MapNodeKind::Attribute,
                title: attr.name.clone(),
                subtitle: if attr.status.is_archived() {
                    Some("Archived".to_owned())
                } else {
                    None
                },
                is_focus: false,
            });
        }
        edges.push(MapEdge {
            from: attr.id,
            to: focus_id,
        });

        // Other skills in the same strength area are two links away.
        if depth < 2 {
            continue;
        }

        let sibling_status = if show_archived {
            StatusFilter::All
        } else {
            StatusFilter::Active
        };
        let siblings = competency_service::list_competencies(
            connection,
            CompetencyFilter {
                status: sibling_status,
                attribute_ids: vec![attr.id],
                ..Default::default()
            },
            CompetencySort::Name,
        )?;
        for sib in siblings {
            if sib.id == focus_id {
                continue;
            }
            if !nodes.iter().any(|n| n.id == sib.id) {
                nodes.push(MapNode {
                    id: sib.id,
                    kind: MapNodeKind::Competency,
                    title: sib.name,
                    subtitle: Some(sib.displayed_level.label().to_owned()),
                    is_focus: false,
                });
            }
            edges.push(MapEdge {
                from: attr.id,
                to: sib.id,
            });
        }
    }

    for rel in &detail.related {
        if !show_archived && rel.status.is_archived() {
            continue;
        }
        if !nodes.iter().any(|n| n.id == rel.competency_id) {
            nodes.push(MapNode {
                id: rel.competency_id,
                kind: MapNodeKind::Competency,
                title: rel.name.clone(),
                subtitle: Some(rel.relation_type.label().to_owned()),
                is_focus: false,
            });
        }
        edges.push(MapEdge {
            from: focus_id,
            to: rel.competency_id,
        });
    }

    for item in knowledge_service::list_knowledge_for_competency(connection, focus_id)? {
        if !show_archived && item.status.is_archived() {
            continue;
        }
        nodes.push(MapNode {
            id: item.id,
            kind: MapNodeKind::Knowledge,
            title: item.title,
            subtitle: Some(item.kind.label().to_owned()),
            is_focus: false,
        });
        edges.push(MapEdge {
            from: focus_id,
            to: item.id,
        });
    }

    let technique_filter = TechniqueFilter {
        competency_ids: vec![focus_id],
        ..Default::default()
    };
    for tech in
        technique_service::list_techniques(connection, &technique_filter, Default::default())?
    {
        nodes.push(MapNode {
            id: tech.id,
            kind: MapNodeKind::Technique,
            title: tech.name,
            subtitle: Some(tech.status.label().to_owned()),
            is_focus: false,
        });
        edges.push(MapEdge {
            from: focus_id,
            to: tech.id,
        });
    }

    for proj in project_service::list_projects_for_competency(connection, focus_id)? {
        if !show_archived && proj.status.is_archived() {
            continue;
        }
        nodes.push(MapNode {
            id: proj.id,
            kind: MapNodeKind::Project,
            title: proj.title,
            subtitle: Some(proj.status.label().to_owned()),
            is_focus: false,
        });
        edges.push(MapEdge {
            from: focus_id,
            to: proj.id,
        });
    }

    for obj in objective_service::list_objectives_for_competency(connection, focus_id)? {
        if !show_archived && obj.status.is_archived() {
            continue;
        }
        nodes.push(MapNode {
            id: obj.id,
            kind: MapNodeKind::Objective,
            title: obj.title,
            subtitle: Some(obj.status.label().to_owned()),
            is_focus: false,
        });
        edges.push(MapEdge {
            from: focus_id,
            to: obj.id,
        });
    }

    let assessments = assessment_service::list_assessments(connection, focus_id, false)?;
    let total_assessments = assessments.len();
    let truncated_assessments = total_assessments.saturating_sub(6);
    for ass in assessments.into_iter().take(6) {
        nodes.push(MapNode {
            id: ass.id,
            kind: MapNodeKind::Assessment,
            title: format!("Level {}", ass.level_awarded.get()),
            subtitle: Some(ass.kind.label().to_owned()),
            is_focus: false,
        });
        edges.push(MapEdge {
            from: focus_id,
            to: ass.id,
        });
        if depth < 2 {
            continue;
        }
        for ev in assessment_service::list_evidence_for_assessment(connection, ass.id)? {
            if !nodes.iter().any(|n| n.id == ev.id) {
                nodes.push(MapNode {
                    id: ev.id,
                    kind: MapNodeKind::Evidence,
                    title: ev.title,
                    subtitle: Some(ev.evidence_type.label().to_owned()),
                    is_focus: false,
                });
            }
            edges.push(MapEdge {
                from: ass.id,
                to: ev.id,
            });
        }
    }

    Ok(Some(MapNeighborhood {
        focus_id,
        focus_title: detail.competency.name,
        nodes,
        edges,
        truncated_assessments,
    }))
}

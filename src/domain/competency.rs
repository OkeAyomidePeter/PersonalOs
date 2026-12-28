use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::attribute::AttributeSummary;
use crate::domain::enums::{
    CompetencyRelationType, CompetencyStatus, RelationDirection, StatusFilter,
};
use crate::domain::ids::EntityId;
use crate::domain::text::{
    MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_optional_text, validate_required_text,
};
use crate::errors::{DataFormatError, ValidationError};

pub const DEFAULT_RUBRIC_JSON: &str = r#"{"version":1,"criteria":[]}"#;
pub const SUPPORTED_RUBRIC_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubricCriterion {
    pub id: EntityId,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub weight: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RubricDefinition {
    pub version: u16,
    #[serde(default)]
    pub criteria: Vec<RubricCriterion>,
}

impl Default for RubricDefinition {
    fn default() -> Self {
        Self::empty()
    }
}

impl RubricDefinition {
    pub const fn empty() -> Self {
        Self {
            version: SUPPORTED_RUBRIC_VERSION,
            criteria: Vec::new(),
        }
    }

    pub fn parse_json(raw: &str) -> Result<Self, DataFormatError> {
        let trimmed = raw.trim();
        if trimmed == "[]" {
            return Ok(Self::empty());
        }
        let parsed: Self =
            serde_json::from_str(trimmed).map_err(|err| DataFormatError::InvalidJson {
                message: format!("rubric JSON is malformed: {err}"),
            })?;
        if parsed.version != SUPPORTED_RUBRIC_VERSION {
            return Err(DataFormatError::InvalidJson {
                message: format!("unsupported rubric version {}", parsed.version),
            });
        }
        Ok(parsed)
    }

    pub fn validate(&self) -> Result<Self, ValidationError> {
        if self.version != SUPPORTED_RUBRIC_VERSION {
            return Err(ValidationError::InvalidFormat {
                field: "rubric version",
                reason: format!("expected version {SUPPORTED_RUBRIC_VERSION}"),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut total_weight: u32 = 0;
        let mut criteria = Vec::with_capacity(self.criteria.len());
        for c in &self.criteria {
            if !seen_ids.insert(c.id) {
                return Err(ValidationError::Conflict {
                    message: "Rubric contains duplicate criterion identifiers.".to_owned(),
                });
            }
            let name = validate_required_text("criterion name", &c.name, MAX_NAME_CHARS)?;
            let description = validate_optional_text(
                "criterion description",
                c.description.as_deref(),
                MAX_DESCRIPTION_CHARS,
            )?;
            if let Some(w) = c.weight {
                if w == 0 {
                    return Err(ValidationError::OutOfRange {
                        field: "criterion weight",
                        min: 1,
                        max: i64::from(u16::MAX),
                        actual: 0,
                    });
                }
                total_weight =
                    total_weight
                        .checked_add(u32::from(w))
                        .ok_or(ValidationError::OutOfRange {
                            field: "total rubric weight",
                            min: 1,
                            max: i64::from(u32::MAX),
                            actual: i64::from(w),
                        })?;
            }
            criteria.push(RubricCriterion {
                id: c.id,
                name,
                description,
                weight: c.weight,
            });
        }
        Ok(Self {
            version: self.version,
            criteria,
        })
    }

    pub fn to_json(&self) -> Result<String, DataFormatError> {
        serde_json::to_string(self).map_err(|err| DataFormatError::InvalidJson {
            message: format!("could not serialise rubric: {err}"),
        })
    }
}

/// An awarded competency level. Level 0 means "unassessed" and is a display
/// state, never a stored assessment value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CompetencyLevel(u8);

impl CompetencyLevel {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 5;

    pub fn new(value: u8) -> Result<Self, ValidationError> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ValidationError::OutOfRange {
                field: "competency level",
                min: i64::from(Self::MIN),
                max: i64::from(Self::MAX),
                actual: i64::from(value),
            })
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// Fixed display label from the product specification. The meaning of each
    /// level is broad; per-competency criteria are user-authored.
    pub const fn label(self) -> &'static str {
        match self.0 {
            1 => "Foundational",
            2 => "Functional",
            3 => "Proficient",
            4 => "Advanced",
            5 => "Specialist / Expert",
            _ => "Unassessed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayedCompetencyLevel {
    #[default]
    Unassessed,
    Estimated {
        level: CompetencyLevel,
        assessed_at_ms: i64,
    },
    Demonstrated {
        level: CompetencyLevel,
        assessed_at_ms: i64,
    },
}

impl DisplayedCompetencyLevel {
    pub const fn is_unassessed(self) -> bool {
        matches!(self, Self::Unassessed)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Unassessed => "Unassessed",
            Self::Estimated { .. } => "Estimated",
            Self::Demonstrated { .. } => "Demonstrated",
        }
    }

    pub fn display_text(self) -> String {
        match self {
            Self::Unassessed => "Unassessed".to_owned(),
            Self::Estimated { level, .. } => {
                format!("Estimate: Level {} ({})", level.get(), level.label())
            }
            Self::Demonstrated { level, .. } => {
                format!("Level {} · {}", level.get(), level.label())
            }
        }
    }
}

/// A specific ability that can be practiced and assessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Competency {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub status: CompetencyStatus,
    pub rubric_json: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

impl Competency {
    pub fn validate_name(name: &str) -> Result<(), ValidationError> {
        validate_required_text("competency name", name, MAX_NAME_CHARS).map(|_| ())
    }

    pub fn normalise_name(name: &str) -> String {
        name.trim().to_owned()
    }

    pub fn validate_relation(
        source: EntityId,
        target: EntityId,
        _relation_type: CompetencyRelationType,
    ) -> Result<(), ValidationError> {
        if source == target {
            return Err(ValidationError::Conflict {
                message: "A competency cannot be related to itself.".to_owned(),
            });
        }
        Ok(())
    }

    pub const fn is_archived(&self) -> bool {
        self.status.is_archived()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCompetency {
    pub name: String,
    pub description: Option<String>,
    pub status: CompetencyStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateCompetency {
    pub name: String,
    pub description: Option<String>,
    pub status: CompetencyStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetencySummary {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub status: CompetencyStatus,
    pub displayed_level: DisplayedCompetencyLevel,
    pub linked_attribute_count: i64,
    pub last_assessed_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedCompetency {
    pub competency_id: EntityId,
    pub name: String,
    pub status: CompetencyStatus,
    pub relation_type: CompetencyRelationType,
    pub direction: RelationDirection,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetencyRelation {
    pub source_id: EntityId,
    pub target_id: EntityId,
    pub relation_type: CompetencyRelationType,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetencyDetail {
    pub competency: Competency,
    pub attributes: Vec<AttributeSummary>,
    pub related: Vec<RelatedCompetency>,
    pub last_assessed_at_ms: Option<i64>,
}

/// List query input. With multiple attribute IDs, a competency matches when it
/// belongs to any selected attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetencyFilter {
    pub status: StatusFilter,
    pub search: String,
    pub attribute_ids: Vec<EntityId>,
}

impl Default for CompetencyFilter {
    fn default() -> Self {
        Self {
            status: StatusFilter::Active,
            search: String::new(),
            attribute_ids: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompetencySort {
    #[default]
    Name,
    LastAssessment,
    LatestUpdate,
}

impl CompetencySort {
    pub const ALL: [Self; 3] = [Self::Name, Self::LastAssessment, Self::LatestUpdate];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::LastAssessment => "Last assessment",
            Self::LatestUpdate => "Latest update",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::text::MAX_DESCRIPTION_CHARS;

    #[test]
    fn competency_levels_are_limited_to_one_through_five() {
        for value in 1..=5 {
            assert_eq!(
                CompetencyLevel::new(value).expect("valid level").get(),
                value
            );
        }
        assert!(matches!(
            CompetencyLevel::new(0),
            Err(ValidationError::OutOfRange { .. })
        ));
        assert!(matches!(
            CompetencyLevel::new(6),
            Err(ValidationError::OutOfRange { .. })
        ));
    }

    #[test]
    fn competency_levels_have_fixed_display_labels() {
        let labels: Vec<&str> = (1..=5)
            .map(|value| CompetencyLevel::new(value).expect("valid level").label())
            .collect();
        assert_eq!(
            labels,
            [
                "Foundational",
                "Functional",
                "Proficient",
                "Advanced",
                "Specialist / Expert",
            ]
        );
    }

    #[test]
    fn unassessed_is_the_default_display_state() {
        let level = DisplayedCompetencyLevel::default();
        assert!(level.is_unassessed());
        assert_eq!(level.label(), "Unassessed");
    }

    #[test]
    fn self_relations_are_forbidden() {
        let id = EntityId::from_u128(7);
        assert!(matches!(
            Competency::validate_relation(id, id, CompetencyRelationType::Related),
            Err(ValidationError::Conflict { .. })
        ));
        assert!(
            Competency::validate_relation(
                EntityId::from_u128(1),
                EntityId::from_u128(2),
                CompetencyRelationType::Prerequisite
            )
            .is_ok()
        );
    }

    #[test]
    fn names_and_filters_use_expected_defaults() {
        assert_eq!(Competency::normalise_name("  Focus  "), "Focus");
        assert!(Competency::validate_name("   ").is_err());
        let name = "é".repeat(MAX_NAME_CHARS + 1);
        assert!(Competency::validate_name(&name).is_err());

        let filter = CompetencyFilter::default();
        assert_eq!(filter.status, StatusFilter::Active);
        assert!(filter.attribute_ids.is_empty());
        assert_eq!(CompetencySort::default(), CompetencySort::Name);
        assert_eq!(MAX_DESCRIPTION_CHARS, 20_000);
        assert_eq!(DEFAULT_RUBRIC_JSON, r#"{"version":1,"criteria":[]}"#);
    }
}

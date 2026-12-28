use crate::domain::ids::EntityId;
use crate::errors::DataFormatError;

/// Status filter shared by list screens. Archived records are hidden unless
/// explicitly requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusFilter {
    #[default]
    Active,
    All,
    Archived,
}

impl StatusFilter {
    pub const ALL: [Self; 3] = [Self::Active, Self::All, Self::Archived];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::All => "All statuses",
            Self::Archived => "Archived",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttributeStatus {
    #[default]
    Active,
    Archived,
}

impl AttributeStatus {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "active" => Ok(Self::Active),
            "archived" => Ok(Self::Archived),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "attribute status",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived",
        }
    }

    pub const fn is_archived(self) -> bool {
        matches!(self, Self::Archived)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompetencyStatus {
    #[default]
    Active,
    Maintenance,
    Dormant,
    Archived,
}

impl CompetencyStatus {
    pub const SELECTABLE: [Self; 3] = [Self::Active, Self::Maintenance, Self::Dormant];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Maintenance => "maintenance",
            Self::Dormant => "dormant",
            Self::Archived => "archived",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "active" => Ok(Self::Active),
            "maintenance" => Ok(Self::Maintenance),
            "dormant" => Ok(Self::Dormant),
            "archived" => Ok(Self::Archived),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "competency status",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Maintenance => "Maintenance",
            Self::Dormant => "Dormant",
            Self::Archived => "Archived",
        }
    }

    pub const fn is_archived(self) -> bool {
        matches!(self, Self::Archived)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompetencyRelationType {
    #[default]
    Prerequisite,
    Subskill,
    Related,
}

impl CompetencyRelationType {
    pub const ALL: [Self; 3] = [Self::Prerequisite, Self::Subskill, Self::Related];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Prerequisite => "prerequisite",
            Self::Subskill => "subskill",
            Self::Related => "related",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "prerequisite" => Ok(Self::Prerequisite),
            "subskill" => Ok(Self::Subskill),
            "related" => Ok(Self::Related),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "competency relation type",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Prerequisite => "Prerequisite",
            Self::Subskill => "Subskill",
            Self::Related => "Related",
        }
    }

    pub const fn is_symmetric(self) -> bool {
        matches!(self, Self::Related)
    }

    /// Symmetric relations are stored once, with the smaller UUID first, so a
    /// reverse duplicate cannot be created. Directed relations keep their
    /// source and target exactly as entered.
    pub fn canonical_pair(self, source: EntityId, target: EntityId) -> (EntityId, EntityId) {
        if self.is_symmetric() && target < source {
            (target, source)
        } else {
            (source, target)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RelationDirection {
    #[default]
    Outgoing,
    Incoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnowledgeKind {
    #[default]
    Discipline,
    Concept,
    Model,
    Resource,
    Note,
}

impl KnowledgeKind {
    pub const ALL: [Self; 5] = [
        Self::Discipline,
        Self::Concept,
        Self::Model,
        Self::Resource,
        Self::Note,
    ];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Discipline => "discipline",
            Self::Concept => "concept",
            Self::Model => "model",
            Self::Resource => "resource",
            Self::Note => "note",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "discipline" => Ok(Self::Discipline),
            "concept" => Ok(Self::Concept),
            "model" => Ok(Self::Model),
            "resource" => Ok(Self::Resource),
            "note" => Ok(Self::Note),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "knowledge item kind",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Discipline => "Discipline",
            Self::Concept => "Concept",
            Self::Model => "Model",
            Self::Resource => "Resource",
            Self::Note => "Note",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnowledgeStatus {
    #[default]
    Active,
    Archived,
}

impl KnowledgeStatus {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "active" => Ok(Self::Active),
            "archived" => Ok(Self::Archived),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "knowledge item status",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived",
        }
    }

    pub const fn is_archived(self) -> bool {
        matches!(self, Self::Archived)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TechniqueStatus {
    #[default]
    Proposed,
    Testing,
    Adopted,
    Rejected,
    Retired,
}

impl TechniqueStatus {
    pub const ALL: [Self; 5] = [
        Self::Proposed,
        Self::Testing,
        Self::Adopted,
        Self::Rejected,
        Self::Retired,
    ];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Testing => "testing",
            Self::Adopted => "adopted",
            Self::Rejected => "rejected",
            Self::Retired => "retired",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "proposed" => Ok(Self::Proposed),
            "testing" => Ok(Self::Testing),
            "adopted" => Ok(Self::Adopted),
            "rejected" => Ok(Self::Rejected),
            "retired" => Ok(Self::Retired),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "technique status",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Proposed => "Proposed",
            Self::Testing => "Testing",
            Self::Adopted => "Adopted",
            Self::Rejected => "Rejected",
            Self::Retired => "Retired",
        }
    }

    /// Historical outcomes remain readable; only explicit reopening returns a
    /// rejected or retired technique to the proposed stage.
    pub const fn can_transition(self, next: Self) -> bool {
        match (self, next) {
            (_, current) if self as u8 == current as u8 => true,
            (Self::Proposed, Self::Testing | Self::Adopted | Self::Rejected) => true,
            (Self::Testing, Self::Adopted | Self::Rejected) => true,
            (Self::Adopted, Self::Retired) => true,
            (Self::Rejected | Self::Retired, Self::Proposed) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechniqueTrialOutcome {
    Worked,
    Mixed,
    NotHelpful,
    Inconclusive,
}

impl TechniqueTrialOutcome {
    pub const ALL: [Self; 4] = [
        Self::Worked,
        Self::Mixed,
        Self::NotHelpful,
        Self::Inconclusive,
    ];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Worked => "worked",
            Self::Mixed => "mixed",
            Self::NotHelpful => "not_helpful",
            Self::Inconclusive => "inconclusive",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "worked" => Ok(Self::Worked),
            "mixed" => Ok(Self::Mixed),
            "not_helpful" => Ok(Self::NotHelpful),
            "inconclusive" => Ok(Self::Inconclusive),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "technique trial outcome",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Worked => "Worked",
            Self::Mixed => "Mixed",
            Self::NotHelpful => "Not helpful",
            Self::Inconclusive => "Inconclusive",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_round_trip_and_reject_unknown_values() {
        for status in [AttributeStatus::Active, AttributeStatus::Archived] {
            assert_eq!(
                AttributeStatus::from_db_value(status.as_db_value()),
                Ok(status)
            );
        }
        for status in [
            CompetencyStatus::Active,
            CompetencyStatus::Maintenance,
            CompetencyStatus::Dormant,
            CompetencyStatus::Archived,
        ] {
            assert_eq!(
                CompetencyStatus::from_db_value(status.as_db_value()),
                Ok(status)
            );
        }
        assert!(AttributeStatus::from_db_value("paused").is_err());
        assert!(CompetencyStatus::from_db_value("paused").is_err());
        assert!(matches!(
            CompetencyStatus::from_db_value(""),
            Err(DataFormatError::UnknownEnum { .. })
        ));
    }

    #[test]
    fn relation_types_round_trip_and_identify_symmetry() {
        for relation in CompetencyRelationType::ALL {
            assert_eq!(
                CompetencyRelationType::from_db_value(relation.as_db_value()),
                Ok(relation)
            );
        }
        assert!(CompetencyRelationType::Related.is_symmetric());
        assert!(!CompetencyRelationType::Prerequisite.is_symmetric());
        assert!(CompetencyRelationType::from_db_value("blocks").is_err());
    }

    #[test]
    fn symmetric_relation_order_is_canonical() {
        let low = EntityId::from_u128(1);
        let high = EntityId::from_u128(2);

        assert_eq!(
            CompetencyRelationType::Related.canonical_pair(high, low),
            (low, high)
        );
        assert_eq!(
            CompetencyRelationType::Related.canonical_pair(low, high),
            (low, high)
        );
        assert_eq!(
            CompetencyRelationType::Prerequisite.canonical_pair(high, low),
            (high, low)
        );
        assert_eq!(
            CompetencyRelationType::Subskill.canonical_pair(high, low),
            (high, low)
        );
    }

    #[test]
    fn knowledge_kinds_and_statuses_round_trip() {
        for kind in KnowledgeKind::ALL {
            assert_eq!(KnowledgeKind::from_db_value(kind.as_db_value()), Ok(kind));
        }
        for status in [KnowledgeStatus::Active, KnowledgeStatus::Archived] {
            assert_eq!(
                KnowledgeStatus::from_db_value(status.as_db_value()),
                Ok(status)
            );
        }
        assert!(KnowledgeKind::from_db_value("topic").is_err());
        assert!(KnowledgeStatus::from_db_value("deleted").is_err());
        assert!(KnowledgeStatus::Archived.is_archived());
        assert!(!KnowledgeStatus::Active.is_archived());
    }

    #[test]
    fn technique_statuses_and_outcomes_round_trip() {
        for status in TechniqueStatus::ALL {
            assert_eq!(
                TechniqueStatus::from_db_value(status.as_db_value()),
                Ok(status)
            );
        }
        for outcome in TechniqueTrialOutcome::ALL {
            assert_eq!(
                TechniqueTrialOutcome::from_db_value(outcome.as_db_value()),
                Ok(outcome)
            );
        }
        assert!(TechniqueStatus::from_db_value("paused").is_err());
        assert!(TechniqueTrialOutcome::from_db_value("great").is_err());
    }

    #[test]
    fn technique_transitions_keep_history_and_allow_reopening() {
        assert!(TechniqueStatus::Proposed.can_transition(TechniqueStatus::Testing));
        assert!(TechniqueStatus::Proposed.can_transition(TechniqueStatus::Adopted));
        assert!(TechniqueStatus::Testing.can_transition(TechniqueStatus::Adopted));
        assert!(TechniqueStatus::Adopted.can_transition(TechniqueStatus::Retired));
        assert!(TechniqueStatus::Rejected.can_transition(TechniqueStatus::Proposed));
        assert!(TechniqueStatus::Retired.can_transition(TechniqueStatus::Proposed));
        assert!(TechniqueStatus::Proposed.can_transition(TechniqueStatus::Proposed));
        assert!(!TechniqueStatus::Rejected.can_transition(TechniqueStatus::Adopted));
        assert!(!TechniqueStatus::Retired.can_transition(TechniqueStatus::Testing));
        assert!(!TechniqueStatus::Adopted.can_transition(TechniqueStatus::Testing));
    }
}

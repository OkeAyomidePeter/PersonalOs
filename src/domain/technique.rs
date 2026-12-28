use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{TechniqueStatus, TechniqueTrialOutcome};
use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_required_text};
use crate::errors::ValidationError;

/// A user-authored method that can be proposed, tried, adopted, rejected, or
/// retired. Trials are append-only history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Technique {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub procedure_md: Option<String>,
    pub source_label: Option<String>,
    pub source_uri: Option<String>,
    pub status: TechniqueStatus,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl Technique {
    pub fn validate_name(name: &str) -> Result<(), ValidationError> {
        validate_required_text("technique name", name, MAX_NAME_CHARS).map(|_| ())
    }

    pub const fn can_transition(from: TechniqueStatus, to: TechniqueStatus) -> bool {
        from.can_transition(to)
    }

    pub fn validate_source_uri(uri: Option<&str>) -> Result<Option<String>, ValidationError> {
        crate::domain::text::validate_openable_uri("source URI", uri)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTechnique {
    pub name: String,
    pub description: Option<String>,
    pub procedure_md: Option<String>,
    pub source_label: Option<String>,
    pub source_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateTechnique {
    pub name: String,
    pub description: Option<String>,
    pub procedure_md: Option<String>,
    pub source_label: Option<String>,
    pub source_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueTrial {
    pub id: EntityId,
    pub technique_id: EntityId,
    pub trial_at_ms: i64,
    pub context: Option<String>,
    pub outcome: TechniqueTrialOutcome,
    pub notes: Option<String>,
    pub created_at_ms: i64,
}

impl TechniqueTrial {
    /// Notes and context are optional; an inconclusive trial is still useful
    /// history. Future dates are checked at the service boundary so the UI can
    /// offer an explicit confirmation.
    pub fn validate(
        trial_at_ms: i64,
        context: Option<&str>,
        outcome: TechniqueTrialOutcome,
        notes: Option<&str>,
    ) -> Result<(), ValidationError> {
        if trial_at_ms <= 0 {
            return Err(ValidationError::OutOfRange {
                field: "trial date",
                min: 1,
                max: i64::MAX,
                actual: trial_at_ms,
            });
        }
        let _ = outcome;
        validate_optional_text_field("trial context", context)?;
        validate_optional_text_field("trial notes", notes)?;
        Ok(())
    }
}

fn validate_optional_text_field(
    field: &'static str,
    value: Option<&str>,
) -> Result<(), ValidationError> {
    let Some(value) = value else {
        return Ok(());
    };
    let chars = value.trim().chars().count();
    if chars > MAX_DESCRIPTION_CHARS {
        return Err(ValidationError::TooLong {
            field,
            max_chars: MAX_DESCRIPTION_CHARS,
            actual_chars: chars,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTechniqueTrial {
    pub trial_at_ms: i64,
    pub context: Option<String>,
    pub outcome: TechniqueTrialOutcome,
    pub notes: Option<String>,
    /// Set when the UI can retry the same submission. Reuse suppresses an
    /// accidental duplicate; a new ID records a genuinely separate trial.
    pub submission_id: Option<EntityId>,
    pub allow_future: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueSummary {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub status: TechniqueStatus,
    pub linked_competency_count: i64,
    pub trial_count: i64,
    pub last_trial_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TechniqueDetail {
    pub technique: Technique,
    pub competencies: Vec<CompetencySummary>,
    pub trials: Vec<TechniqueTrial>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TechniqueFilter {
    /// `None` means the active lifecycle: everything except rejected/retired.
    pub status: Option<TechniqueStatus>,
    pub search: String,
    pub competency_ids: Vec<EntityId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TechniqueSort {
    #[default]
    Name,
    LastTrial,
    LatestUpdate,
}

impl TechniqueSort {
    pub const ALL: [Self; 3] = [Self::Name, Self::LastTrial, Self::LatestUpdate];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::LastTrial => "Last trial",
            Self::LatestUpdate => "Latest update",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::text::MAX_NAME_CHARS;

    #[test]
    fn names_are_required_trimmed_and_bounded() {
        assert!(Technique::validate_name("  Practice loop  ").is_ok());
        assert!(matches!(
            Technique::validate_name(" "),
            Err(ValidationError::Required { .. })
        ));
        assert!(matches!(
            Technique::validate_name(&"x".repeat(MAX_NAME_CHARS + 1)),
            Err(ValidationError::TooLong { .. })
        ));
    }

    #[test]
    fn trials_allow_empty_notes_but_reject_invalid_timestamps_and_overlong_text() {
        let outcome = TechniqueTrialOutcome::Inconclusive;
        assert!(TechniqueTrial::validate(1_000, None, outcome, None).is_ok());
        assert!(matches!(
            TechniqueTrial::validate(0, None, outcome, None),
            Err(ValidationError::OutOfRange { .. })
        ));
        assert!(matches!(
            TechniqueTrial::validate(1_000, Some(&"x".repeat(20_001)), outcome, None),
            Err(ValidationError::TooLong { .. })
        ));
    }

    #[test]
    fn transitions_delegate_to_the_status_rules() {
        assert!(Technique::can_transition(
            TechniqueStatus::Proposed,
            TechniqueStatus::Testing
        ));
        assert!(!Technique::can_transition(
            TechniqueStatus::Rejected,
            TechniqueStatus::Testing
        ));
    }

    #[test]
    fn default_filter_shows_the_active_lifecycle() {
        let filter = TechniqueFilter::default();
        assert_eq!(filter.status, None);
        assert!(filter.competency_ids.is_empty());
        assert_eq!(TechniqueSort::default(), TechniqueSort::Name);
    }
}

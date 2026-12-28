use crate::domain::competency::CompetencyLevel;
use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_required_text};
use crate::errors::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssessmentKind {
    Estimate,
    Demonstrated,
}

impl AssessmentKind {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Estimate => "estimate",
            Self::Demonstrated => "demonstrated",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, crate::errors::DataFormatError> {
        match value {
            "estimate" => Ok(Self::Estimate),
            "demonstrated" => Ok(Self::Demonstrated),
            _ => Err(crate::errors::DataFormatError::UnknownEnum {
                kind: "assessment kind",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Estimate => "Initial estimate",
            Self::Demonstrated => "Demonstrated assessment",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confidence(u8);

impl Confidence {
    pub fn new(value: u8) -> Result<Self, ValidationError> {
        if (1..=5).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ValidationError::OutOfRange {
                field: "confidence",
                min: 1,
                max: 5,
                actual: i64::from(value),
            })
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assessment {
    pub id: EntityId,
    pub competency_id: EntityId,
    pub kind: AssessmentKind,
    pub assessment_type: String,
    pub assessed_at_ms: i64,
    pub level_awarded: CompetencyLevel,
    pub confidence: Option<Confidence>,
    pub summary: Option<String>,
    pub rubric_snapshot_json: String,
    pub is_voided: bool,
    pub void_reason: Option<String>,
    pub voided_at_ms: Option<i64>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssessmentDraft {
    pub competency_id: EntityId,
    pub kind: AssessmentKind,
    pub assessment_type: String,
    pub assessed_at_ms: i64,
    pub level_awarded: u8,
    pub confidence: Option<u8>,
    pub summary: Option<String>,
    /// Snapshot is supplied by the service from the competency's current rubric.
    pub rubric_snapshot_json: String,
    /// UI confirmation for assessing an archived competency.
    pub confirm_archived_competency: bool,
}

impl AssessmentDraft {
    pub fn validate(&self) -> Result<ValidatedAssessmentDraft, ValidationError> {
        let assessment_type =
            validate_required_text("assessment type", &self.assessment_type, MAX_NAME_CHARS)?;
        if self.assessed_at_ms <= 0 {
            return Err(ValidationError::OutOfRange {
                field: "assessment date",
                min: 1,
                max: i64::MAX,
                actual: self.assessed_at_ms,
            });
        }
        let level_awarded = CompetencyLevel::new(self.level_awarded)?;
        let confidence = self.confidence.map(Confidence::new).transpose()?;
        let summary = crate::domain::text::validate_optional_text(
            "summary",
            self.summary.as_deref(),
            MAX_DESCRIPTION_CHARS,
        )?;
        if self.rubric_snapshot_json.trim().is_empty() {
            return Err(ValidationError::Required {
                field: "rubric snapshot",
            });
        }
        Ok(ValidatedAssessmentDraft {
            competency_id: self.competency_id,
            kind: self.kind,
            assessment_type,
            assessed_at_ms: self.assessed_at_ms,
            level_awarded,
            confidence,
            summary,
            rubric_snapshot_json: self.rubric_snapshot_json.clone(),
            confirm_archived_competency: self.confirm_archived_competency,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAssessmentDraft {
    pub competency_id: EntityId,
    pub kind: AssessmentKind,
    pub assessment_type: String,
    pub assessed_at_ms: i64,
    pub level_awarded: CompetencyLevel,
    pub confidence: Option<Confidence>,
    pub summary: Option<String>,
    pub rubric_snapshot_json: String,
    pub confirm_archived_competency: bool,
}

pub fn validate_void_reason(reason: &str) -> Result<String, ValidationError> {
    validate_required_text("void reason", reason, MAX_DESCRIPTION_CHARS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssessmentLevelInput {
    pub kind: AssessmentKind,
    pub is_voided: bool,
    pub level_awarded: CompetencyLevel,
    pub assessed_at_ms: i64,
    pub created_at_ms: i64,
    pub id: EntityId,
}

/// Current level is derived from the latest non-voided demonstrated assessment only.
/// Estimates remain visible history but never set demonstrated competence.
pub fn derive_displayed_level(
    assessments: &[AssessmentLevelInput],
) -> crate::domain::competency::DisplayedCompetencyLevel {
    let current = assessments
        .iter()
        .copied()
        .filter(|assessment| {
            !assessment.is_voided && assessment.kind == AssessmentKind::Demonstrated
        })
        .max_by_key(|assessment| {
            (
                assessment.assessed_at_ms,
                assessment.created_at_ms,
                assessment.id.to_string(),
            )
        });

    match current {
        Some(assessment) => crate::domain::competency::DisplayedCompetencyLevel::Demonstrated {
            level: assessment.level_awarded,
            assessed_at_ms: assessment.assessed_at_ms,
        },
        None => crate::domain::competency::DisplayedCompetencyLevel::Unassessed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::competency::DisplayedCompetencyLevel;

    fn input(
        kind: AssessmentKind,
        is_voided: bool,
        level: u8,
        assessed_at_ms: i64,
        created_at_ms: i64,
        id: u128,
    ) -> AssessmentLevelInput {
        AssessmentLevelInput {
            kind,
            is_voided,
            level_awarded: CompetencyLevel::new(level).expect("level"),
            assessed_at_ms,
            created_at_ms,
            id: EntityId::from_u128(id),
        }
    }

    #[test]
    fn draft_validation_rejects_invalid_level_confidence_and_blank_type() {
        let base = AssessmentDraft {
            competency_id: EntityId::from_u128(1),
            kind: AssessmentKind::Demonstrated,
            assessment_type: "Recorded review".to_owned(),
            assessed_at_ms: 1_000,
            level_awarded: 3,
            confidence: Some(4),
            summary: Some("  solid  ".to_owned()),
            rubric_snapshot_json: "[]".to_owned(),
            confirm_archived_competency: false,
        };
        let valid = base.clone().validate().expect("valid");
        assert_eq!(valid.summary.as_deref(), Some("solid"));
        assert_eq!(valid.confidence.expect("confidence").get(), 4);

        let mut bad = base.clone();
        bad.level_awarded = 0;
        assert!(bad.validate().is_err());
        bad.level_awarded = 6;
        assert!(bad.validate().is_err());

        let mut bad_conf = base.clone();
        bad_conf.confidence = Some(0);
        assert!(bad_conf.validate().is_err());

        let mut blank = base;
        blank.assessment_type = "   ".to_owned();
        assert!(matches!(
            blank.validate(),
            Err(ValidationError::Required { .. })
        ));
    }

    #[test]
    fn estimates_never_set_current_level() {
        let level =
            derive_displayed_level(&[input(AssessmentKind::Estimate, false, 4, 100, 100, 1)]);
        assert_eq!(level, DisplayedCompetencyLevel::Unassessed);
    }

    #[test]
    fn latest_non_voided_demonstrated_assessment_wins() {
        let level = derive_displayed_level(&[
            input(AssessmentKind::Demonstrated, false, 2, 100, 100, 1),
            input(AssessmentKind::Demonstrated, false, 4, 200, 200, 2),
            input(AssessmentKind::Estimate, false, 5, 300, 300, 3),
            input(AssessmentKind::Demonstrated, true, 5, 400, 400, 4),
        ]);
        assert_eq!(
            level,
            DisplayedCompetencyLevel::Demonstrated {
                level: CompetencyLevel::new(4).expect("level"),
                assessed_at_ms: 200,
            }
        );
    }

    #[test]
    fn backdated_and_tied_assessments_are_deterministic() {
        let level = derive_displayed_level(&[
            input(AssessmentKind::Demonstrated, false, 2, 200, 100, 1),
            input(AssessmentKind::Demonstrated, false, 3, 200, 200, 2),
            input(AssessmentKind::Demonstrated, false, 1, 150, 999, 3),
        ]);
        assert_eq!(
            level,
            DisplayedCompetencyLevel::Demonstrated {
                level: CompetencyLevel::new(3).expect("level"),
                assessed_at_ms: 200,
            }
        );
    }

    #[test]
    fn void_reason_is_required() {
        assert!(validate_void_reason("  ").is_err());
        assert_eq!(
            validate_void_reason(" entered in error ").expect("ok"),
            "entered in error"
        );
    }
}

use std::collections::BTreeSet;

use crate::domain::ids::EntityId;
use crate::domain::text::{
    MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_optional_text, validate_required_text,
};
use crate::errors::{DataFormatError, ValidationError};

pub const MAX_PLANNED_MINUTES: u16 = 1440;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngagementStatus {
    Active,
    Completed,
    Partial,
    Interrupted,
}

impl EngagementStatus {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Partial => "partial",
            Self::Interrupted => "interrupted",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "active" => Ok(Self::Active),
            "completed" => Ok(Self::Completed),
            "partial" => Ok(Self::Partial),
            "interrupted" => Ok(Self::Interrupted),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "engagement status",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Completed => "Completed",
            Self::Partial => "Partial",
            Self::Interrupted => "Interrupted",
        }
    }

    pub const fn is_terminal(self) -> bool {
        !matches!(self, Self::Active)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EngagementFactor {
    Interest,
    Novelty,
    Challenge,
    Urgency,
    Passion,
}

impl EngagementFactor {
    pub const ALL: [Self; 5] = [
        Self::Interest,
        Self::Novelty,
        Self::Challenge,
        Self::Urgency,
        Self::Passion,
    ];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Interest => "interest",
            Self::Novelty => "novelty",
            Self::Challenge => "challenge",
            Self::Urgency => "urgency",
            Self::Passion => "passion",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "interest" => Ok(Self::Interest),
            "novelty" => Ok(Self::Novelty),
            "challenge" => Ok(Self::Challenge),
            "urgency" => Ok(Self::Urgency),
            "passion" => Ok(Self::Passion),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "engagement factor",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Interest => "I — Interest",
            Self::Novelty => "N — Novelty",
            Self::Challenge => "C — Challenge",
            Self::Urgency => "U — Urgency",
            Self::Passion => "P — Passion",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Interest => "The task needs to capture attention or curiosity.",
            Self::Novelty => {
                "Something new, different, or stimulating can help activate engagement."
            }
            Self::Challenge => {
                "The task needs an appropriate level of difficulty to make it engaging."
            }
            Self::Urgency => {
                "A deadline, time constraint, or immediate consequence can create pressure to act."
            }
            Self::Passion => {
                "A meaningful personal connection or emotional investment can make the task worth pursuing."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFactor {
    pub factor: EngagementFactor,
    pub intervention: Option<String>,
    pub helpfulness: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFactorDraft {
    pub factor: EngagementFactor,
    pub intervention: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartSessionDraft {
    pub task_label: String,
    pub objective_id: Option<EntityId>,
    pub competency_id: Option<EntityId>,
    pub planned_duration_minutes: Option<u16>,
    pub factors: Vec<SessionFactorDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedStartSession {
    pub task_label: String,
    pub objective_id: Option<EntityId>,
    pub competency_id: Option<EntityId>,
    pub planned_duration_minutes: Option<u16>,
    pub factors: Vec<SessionFactorDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactorFeedback {
    pub factor: EngagementFactor,
    pub helpfulness: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngagementSession {
    pub id: EntityId,
    pub task_label: String,
    pub objective_id: Option<EntityId>,
    pub competency_id: Option<EntityId>,
    pub status: EngagementStatus,
    pub planned_duration_minutes: Option<u16>,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub actual_duration_seconds: Option<i64>,
    pub outcome_notes: Option<String>,
    pub created_at_ms: i64,
    pub factors: Vec<SessionFactor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FactorStats {
    pub factor: EngagementFactor,
    pub selected_count: u64,
    pub rated_count: u64,
    pub average_helpfulness: Option<f64>,
}

impl EngagementSession {
    pub fn validate_start(
        draft: &StartSessionDraft,
    ) -> Result<ValidatedStartSession, ValidationError> {
        let task_label = validate_required_text("task label", &draft.task_label, MAX_NAME_CHARS)?;
        if let Some(minutes) = draft.planned_duration_minutes
            && !(1..=MAX_PLANNED_MINUTES).contains(&minutes)
        {
            return Err(ValidationError::OutOfRange {
                field: "planned duration",
                min: 1,
                max: i64::from(MAX_PLANNED_MINUTES),
                actual: i64::from(minutes),
            });
        }
        let mut seen = BTreeSet::new();
        let mut factors = Vec::new();
        for f in &draft.factors {
            if !seen.insert(f.factor) {
                return Err(ValidationError::Conflict {
                    message: format!("Duplicate factor selection: {}", f.factor.label()),
                });
            }
            let intervention = validate_optional_text(
                "factor intervention",
                f.intervention.as_deref(),
                MAX_DESCRIPTION_CHARS,
            )?;
            factors.push(SessionFactorDraft {
                factor: f.factor,
                intervention,
            });
        }
        Ok(ValidatedStartSession {
            task_label,
            objective_id: draft.objective_id,
            competency_id: draft.competency_id,
            planned_duration_minutes: draft.planned_duration_minutes,
            factors,
        })
    }

    pub fn elapsed_seconds(&self, now_ms: i64) -> (i64, bool) {
        let end = self.ended_at_ms.unwrap_or(now_ms);
        if end < self.started_at_ms {
            (0, true)
        } else {
            ((end - self.started_at_ms) / 1000, false)
        }
    }

    pub fn remaining_seconds(&self, now_ms: i64) -> Option<i64> {
        let planned = i64::from(self.planned_duration_minutes?) * 60;
        let (elapsed, _) = self.elapsed_seconds(now_ms);
        Some(planned - elapsed)
    }
}

pub fn validate_helpfulness(value: Option<u8>) -> Result<Option<u8>, ValidationError> {
    if let Some(v) = value
        && !(1..=5).contains(&v)
    {
        return Err(ValidationError::OutOfRange {
            field: "helpfulness rating",
            min: 1,
            max: 5,
            actual: i64::from(v),
        });
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_start_draft_and_rejects_bad_duration_or_duplicate_factors() {
        let ok = EngagementSession::validate_start(&StartSessionDraft {
            task_label: "  Study CPU pipelining  ".to_owned(),
            objective_id: None,
            competency_id: None,
            planned_duration_minutes: Some(30),
            factors: vec![],
        })
        .expect("zero factors valid");
        assert_eq!(ok.task_label, "Study CPU pipelining");

        assert!(
            EngagementSession::validate_start(&StartSessionDraft {
                task_label: "   ".to_owned(),
                objective_id: None,
                competency_id: None,
                planned_duration_minutes: None,
                factors: vec![],
            })
            .is_err()
        );

        assert!(
            EngagementSession::validate_start(&StartSessionDraft {
                task_label: "Test".to_owned(),
                objective_id: None,
                competency_id: None,
                planned_duration_minutes: Some(0),
                factors: vec![],
            })
            .is_err()
        );

        assert!(
            EngagementSession::validate_start(&StartSessionDraft {
                task_label: "Test".to_owned(),
                objective_id: None,
                competency_id: None,
                planned_duration_minutes: Some(1441),
                factors: vec![],
            })
            .is_err()
        );

        assert!(
            EngagementSession::validate_start(&StartSessionDraft {
                task_label: "Test".to_owned(),
                objective_id: None,
                competency_id: None,
                planned_duration_minutes: None,
                factors: vec![
                    SessionFactorDraft {
                        factor: EngagementFactor::Interest,
                        intervention: None,
                    },
                    SessionFactorDraft {
                        factor: EngagementFactor::Interest,
                        intervention: None,
                    },
                ],
            })
            .is_err()
        );
    }

    #[test]
    fn elapsed_clamps_backwards_clock_and_calculates_remaining() {
        let session = EngagementSession {
            id: EntityId::from_u128(1),
            task_label: "Task".to_owned(),
            objective_id: None,
            competency_id: None,
            status: EngagementStatus::Active,
            planned_duration_minutes: Some(30),
            started_at_ms: 100_000,
            ended_at_ms: None,
            actual_duration_seconds: None,
            outcome_notes: None,
            created_at_ms: 100_000,
            factors: vec![],
        };
        assert_eq!(session.elapsed_seconds(50_000), (0, true));
        assert_eq!(session.elapsed_seconds(160_000), (60, false));
        assert_eq!(session.remaining_seconds(160_000), Some(1740));
        assert_eq!(session.remaining_seconds(2_000_000), Some(-100));
    }
}

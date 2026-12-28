use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_DESCRIPTION_CHARS, validate_required_text};
use crate::errors::ValidationError;

pub const XP_DEMONSTRATED_ASSESSMENT: i64 = 15;
pub const XP_COMPLETED_TECHNIQUE_TRIAL: i64 = 5;
pub const XP_PROJECT_COMPLETED: i64 = 25;
pub const XP_REVIEW_CREATED: i64 = 5;
pub const XP_COMPLETED_SESSION: i64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XpEvent {
    pub id: EntityId,
    pub event_type: String,
    pub points: i64,
    pub source_type: String,
    pub source_id: String,
    pub description: String,
    pub created_at_ms: i64,
    pub is_voided: bool,
    pub void_reason: Option<String>,
    pub voided_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XpEventDraft {
    pub event_type: String,
    pub points: i64,
    pub source_type: String,
    pub source_id: String,
    pub description: String,
}

impl XpEventDraft {
    pub fn validate(&self) -> Result<ValidatedXpEventDraft, ValidationError> {
        let event_type = validate_required_text("XP event type", &self.event_type, 64)?;
        let source_type = validate_required_text("XP source type", &self.source_type, 64)?;
        let source_id = validate_required_text("XP source id", &self.source_id, 64)?;
        if self.points <= 0 {
            return Err(ValidationError::OutOfRange {
                field: "XP points",
                min: 1,
                max: i64::MAX,
                actual: self.points,
            });
        }
        let description =
            validate_required_text("XP description", &self.description, MAX_DESCRIPTION_CHARS)?;
        Ok(ValidatedXpEventDraft {
            event_type,
            points: self.points,
            source_type,
            source_id,
            description,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedXpEventDraft {
    pub event_type: String,
    pub points: i64,
    pub source_type: String,
    pub source_id: String,
    pub description: String,
}

pub fn validate_void_reason(reason: &str) -> Result<String, ValidationError> {
    validate_required_text("void reason", reason, MAX_DESCRIPTION_CHARS)
}

pub fn calculate_balance(events: &[XpEvent]) -> Result<i64, ValidationError> {
    let mut total: i64 = 0;
    for event in events {
        if event.is_voided {
            continue;
        }
        total = total
            .checked_add(event.points)
            .ok_or(ValidationError::Conflict {
                message: "XP balance overflowed the supported range.".to_owned(),
            })?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(points: i64, voided: bool) -> XpEvent {
        XpEvent {
            id: EntityId::from_u128(points as u128 + 1),
            event_type: "test".to_owned(),
            points,
            source_type: "test".to_owned(),
            source_id: "1".to_owned(),
            description: "d".to_owned(),
            created_at_ms: 1,
            is_voided: voided,
            void_reason: None,
            voided_at_ms: None,
        }
    }

    #[test]
    fn balance_excludes_voided_and_checks_overflow() {
        assert_eq!(
            calculate_balance(&[event(10, false), event(5, true), event(2, false)]).unwrap(),
            12
        );
        assert!(calculate_balance(&[event(i64::MAX, false), event(1, false)]).is_err());
    }

    #[test]
    fn draft_requires_source_and_positive_points() {
        let draft = XpEventDraft {
            event_type: "x".into(),
            points: 1,
            source_type: "assessment".into(),
            source_id: "id".into(),
            description: "d".into(),
        };
        assert!(draft.validate().is_ok());
        let bad = XpEventDraft {
            points: 0,
            ..draft.clone()
        };
        assert!(bad.validate().is_err());
        let bad = XpEventDraft {
            source_id: " ".into(),
            ..draft
        };
        assert!(bad.validate().is_err());
    }
}

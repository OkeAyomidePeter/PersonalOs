use crate::domain::ids::EntityId;
use crate::domain::text::{
    MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_optional_text, validate_required_text,
};
use crate::errors::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectiveStatus {
    Active,
    Paused,
    Completed,
    Cancelled,
    Archived,
}

impl ObjectiveStatus {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Archived => "archived",
        }
    }
    pub fn from_db_value(value: &str) -> Result<Self, crate::errors::DataFormatError> {
        match value {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "completed" => Ok(Self::Completed),
            "cancelled" => Ok(Self::Cancelled),
            "archived" => Ok(Self::Archived),
            _ => Err(crate::errors::DataFormatError::UnknownEnum {
                kind: "objective status",
                value: value.to_owned(),
            }),
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Completed => "Completed",
            Self::Cancelled => "Cancelled",
            Self::Archived => "Archived",
        }
    }
    pub const fn is_archived(self) -> bool {
        matches!(self, Self::Archived)
    }

    pub const fn is_completed(self) -> bool {
        matches!(self, Self::Completed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    pub id: EntityId,
    pub title: String,
    pub description: Option<String>,
    pub status: ObjectiveStatus,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completed_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveDraft {
    pub title: String,
    pub description: Option<String>,
    pub status: ObjectiveStatus,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
}

pub fn validate_objective_draft(draft: &ObjectiveDraft) -> Result<ObjectiveDraft, ValidationError> {
    let title = validate_required_text("objective title", &draft.title, MAX_NAME_CHARS)?;
    let description = validate_optional_text(
        "description",
        draft.description.as_deref(),
        MAX_DESCRIPTION_CHARS,
    )?;
    let start_date =
        super::project::validate_optional_iso_date("start date", draft.start_date.as_deref())?;
    let target_date =
        super::project::validate_optional_iso_date("target date", draft.target_date.as_deref())?;
    Ok(ObjectiveDraft {
        title,
        description,
        status: draft.status,
        start_date,
        target_date,
    })
}

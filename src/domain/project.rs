use crate::domain::ids::EntityId;
use crate::domain::text::{
    MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_optional_text, validate_required_text,
};
use crate::errors::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectStatus {
    Active,
    Paused,
    Completed,
    Cancelled,
    Archived,
}

impl ProjectStatus {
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
                kind: "project status",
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
pub struct Project {
    pub id: EntityId,
    pub title: String,
    pub description: Option<String>,
    pub status: ProjectStatus,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub completed_at_ms: Option<i64>,
    pub notes_md: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDraft {
    pub title: String,
    pub description: Option<String>,
    pub status: ProjectStatus,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub notes_md: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedProjectDraft {
    pub title: String,
    pub description: Option<String>,
    pub status: ProjectStatus,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub notes_md: Option<String>,
}

pub fn validate_project_draft(
    draft: &ProjectDraft,
) -> Result<ValidatedProjectDraft, ValidationError> {
    let title = validate_required_text("project title", &draft.title, MAX_NAME_CHARS)?;
    let description = validate_optional_text(
        "description",
        draft.description.as_deref(),
        MAX_DESCRIPTION_CHARS,
    )?;
    let notes_md =
        validate_optional_text("notes", draft.notes_md.as_deref(), MAX_DESCRIPTION_CHARS)?;
    let start_date = validate_optional_iso_date("start date", draft.start_date.as_deref())?;
    let target_date = validate_optional_iso_date("target date", draft.target_date.as_deref())?;
    if let (Some(start), Some(target)) = (&start_date, &target_date)
        && start > target
    {
        // warning-level in spec; service will warn, domain allows but we keep normalized
    }
    Ok(ValidatedProjectDraft {
        title,
        description,
        status: draft.status,
        start_date,
        target_date,
        notes_md,
    })
}

pub fn validate_optional_iso_date(
    field: &'static str,
    value: Option<&str>,
) -> Result<Option<String>, ValidationError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    // strict YYYY-MM-DD
    let parsed = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d").map_err(|_| {
        ValidationError::InvalidFormat {
            field,
            reason: "must be YYYY-MM-DD".to_owned(),
        }
    })?;
    Ok(Some(parsed.format("%Y-%m-%d").to_string()))
}

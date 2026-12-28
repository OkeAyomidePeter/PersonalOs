use crate::domain::ids::EntityId;
use crate::domain::text::{
    MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_optional_text, validate_required_text,
};
use crate::errors::ValidationError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub id: EntityId,
    pub title: String,
    pub review_type: String,
    pub review_date: String,
    pub body_md: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewDraft {
    pub title: String,
    pub review_type: String,
    pub review_date: String,
    pub body_md: String,
}

pub fn validate_review_draft(draft: &ReviewDraft) -> Result<ReviewDraft, ValidationError> {
    let title = validate_required_text("review title", &draft.title, MAX_NAME_CHARS)?;
    let review_type = validate_required_text("review type", &draft.review_type, MAX_NAME_CHARS)?;
    let review_date =
        super::project::validate_optional_iso_date("review date", Some(&draft.review_date))?
            .ok_or(ValidationError::Required {
                field: "review date",
            })?;
    let body_md =
        validate_optional_text("review body", Some(&draft.body_md), MAX_DESCRIPTION_CHARS)?
            .unwrap_or_default();
    Ok(ReviewDraft {
        title,
        review_type,
        review_date,
        body_md,
    })
}

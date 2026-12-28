use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_DESCRIPTION_CHARS, MAX_NAME_CHARS, validate_required_text};
use crate::errors::ValidationError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceType {
    Text,
    File,
    Link,
    Measurement,
    Feedback,
    Other,
}

impl EvidenceType {
    pub const ALL: [Self; 6] = [
        Self::Text,
        Self::File,
        Self::Link,
        Self::Measurement,
        Self::Feedback,
        Self::Other,
    ];

    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::File => "file",
            Self::Link => "link",
            Self::Measurement => "measurement",
            Self::Feedback => "feedback",
            Self::Other => "other",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, crate::errors::DataFormatError> {
        match value {
            "text" => Ok(Self::Text),
            "file" => Ok(Self::File),
            "link" => Ok(Self::Link),
            "measurement" => Ok(Self::Measurement),
            "feedback" => Ok(Self::Feedback),
            "other" => Ok(Self::Other),
            _ => Err(crate::errors::DataFormatError::UnknownEnum {
                kind: "evidence type",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::File => "File",
            Self::Link => "Link",
            Self::Measurement => "Measurement",
            Self::Feedback => "Feedback",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    pub id: EntityId,
    pub title: String,
    pub evidence_type: EvidenceType,
    pub description: Option<String>,
    pub text_content: Option<String>,
    pub external_uri: Option<String>,
    pub local_file_path: Option<String>,
    pub captured_at_ms: Option<i64>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvidence {
    pub title: String,
    pub evidence_type: EvidenceType,
    pub description: Option<String>,
    pub text_content: Option<String>,
    pub external_uri: Option<String>,
    pub local_file_path: Option<String>,
    pub captured_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateEvidence {
    pub title: String,
    pub evidence_type: EvidenceType,
    pub description: Option<String>,
    pub text_content: Option<String>,
    pub external_uri: Option<String>,
    pub local_file_path: Option<String>,
    pub captured_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedEvidence {
    pub title: String,
    pub evidence_type: EvidenceType,
    pub description: Option<String>,
    pub text_content: Option<String>,
    pub external_uri: Option<String>,
    pub local_file_path: Option<String>,
    pub captured_at_ms: Option<i64>,
}

pub fn validate_evidence(
    draft: &NewEvidenceLike<'_>,
) -> Result<ValidatedEvidence, ValidationError> {
    let title = validate_required_text("evidence title", draft.title, MAX_NAME_CHARS)?;
    let description = crate::domain::text::validate_optional_text(
        "description",
        draft.description,
        MAX_DESCRIPTION_CHARS,
    )?;
    let text_content = crate::domain::text::validate_optional_text(
        "text content",
        draft.text_content,
        MAX_DESCRIPTION_CHARS,
    )?;
    let external_uri =
        crate::domain::text::validate_openable_uri("source URI", draft.external_uri)?;
    let local_file_path = crate::domain::text::validate_optional_text(
        "local file reference",
        draft.local_file_path,
        MAX_DESCRIPTION_CHARS,
    )?;
    if let Some(captured_at_ms) = draft.captured_at_ms
        && captured_at_ms <= 0
    {
        return Err(ValidationError::OutOfRange {
            field: "captured date",
            min: 1,
            max: i64::MAX,
            actual: captured_at_ms,
        });
    }
    Ok(ValidatedEvidence {
        title,
        evidence_type: draft.evidence_type,
        description,
        text_content,
        external_uri,
        local_file_path,
        captured_at_ms: draft.captured_at_ms,
    })
}

pub struct NewEvidenceLike<'a> {
    pub title: &'a str,
    pub evidence_type: EvidenceType,
    pub description: Option<&'a str>,
    pub text_content: Option<&'a str>,
    pub external_uri: Option<&'a str>,
    pub local_file_path: Option<&'a str>,
    pub captured_at_ms: Option<i64>,
}

impl<'a> From<&'a NewEvidence> for NewEvidenceLike<'a> {
    fn from(value: &'a NewEvidence) -> Self {
        Self {
            title: &value.title,
            evidence_type: value.evidence_type,
            description: value.description.as_deref(),
            text_content: value.text_content.as_deref(),
            external_uri: value.external_uri.as_deref(),
            local_file_path: value.local_file_path.as_deref(),
            captured_at_ms: value.captured_at_ms,
        }
    }
}

impl<'a> From<&'a UpdateEvidence> for NewEvidenceLike<'a> {
    fn from(value: &'a UpdateEvidence) -> Self {
        Self {
            title: &value.title,
            evidence_type: value.evidence_type,
            description: value.description.as_deref(),
            text_content: value.text_content.as_deref(),
            external_uri: value.external_uri.as_deref(),
            local_file_path: value.local_file_path.as_deref(),
            captured_at_ms: value.captured_at_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_requires_title_and_accepts_file_only_reference() {
        let valid = validate_evidence(&NewEvidenceLike {
            title: "Demo recording",
            evidence_type: EvidenceType::File,
            description: None,
            text_content: None,
            external_uri: None,
            local_file_path: Some("/missing/file.mp4"),
            captured_at_ms: None,
        })
        .expect("valid");
        assert_eq!(valid.local_file_path.as_deref(), Some("/missing/file.mp4"));

        let err = validate_evidence(&NewEvidenceLike {
            title: "  ",
            evidence_type: EvidenceType::Text,
            description: None,
            text_content: Some("note"),
            external_uri: None,
            local_file_path: None,
            captured_at_ms: None,
        });
        assert!(matches!(err, Err(ValidationError::Required { .. })));
    }

    #[test]
    fn evidence_rejects_invalid_uri_but_preserves_missing_local_path() {
        let err = validate_evidence(&NewEvidenceLike {
            title: "Bad link",
            evidence_type: EvidenceType::Link,
            description: None,
            text_content: None,
            external_uri: Some("javascript:alert(1)"),
            local_file_path: None,
            captured_at_ms: None,
        });
        assert!(matches!(err, Err(ValidationError::InvalidFormat { .. })));
    }
}

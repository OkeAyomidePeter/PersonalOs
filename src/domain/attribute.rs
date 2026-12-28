use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{AttributeStatus, StatusFilter};
use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_NAME_CHARS, validate_required_text};
use crate::errors::ValidationError;

/// A broad area of capability. Attributes group competencies but never carry an
/// aggregate score of their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub status: AttributeStatus,
    pub sort_order: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

impl Attribute {
    pub fn validate_name(name: &str) -> Result<(), ValidationError> {
        validate_required_text("attribute name", name, MAX_NAME_CHARS).map(|_| ())
    }

    pub fn normalise_name(name: &str) -> String {
        name.trim().to_owned()
    }

    pub const fn is_archived(&self) -> bool {
        self.status.is_archived()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAttribute {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAttribute {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeSummary {
    pub id: EntityId,
    pub name: String,
    pub description: Option<String>,
    pub status: AttributeStatus,
    pub sort_order: i64,
    pub linked_competency_count: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeDetail {
    pub attribute: Attribute,
    pub competencies: Vec<CompetencySummary>,
}

/// List query input. `search` is trimmed and treated as empty when blank.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeFilter {
    pub status: StatusFilter,
    pub search: String,
}

impl Default for AttributeFilter {
    fn default() -> Self {
        Self {
            status: StatusFilter::Active,
            search: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AttributeSort {
    #[default]
    Name,
    Manual,
}

impl AttributeSort {
    pub const ALL: [Self; 2] = [Self::Name, Self::Manual];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::Manual => "Manual order",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::text::MAX_DESCRIPTION_CHARS;

    #[test]
    fn names_are_trimmed_and_validated() {
        assert!(Attribute::validate_name("  Health  ").is_ok());
        assert_eq!(Attribute::normalise_name("  Health  "), "Health");
        assert_eq!(
            Attribute::validate_name("   "),
            Err(ValidationError::Required {
                field: "attribute name"
            })
        );
    }

    #[test]
    fn unicode_names_within_the_limit_are_accepted() {
        let name = "能力 — santé & well-being".to_owned();
        assert!(Attribute::validate_name(&name).is_ok());
    }

    #[test]
    fn overlong_names_are_rejected() {
        let name = "x".repeat(MAX_NAME_CHARS + 1);
        assert!(matches!(
            Attribute::validate_name(&name),
            Err(ValidationError::TooLong { .. })
        ));
    }

    #[test]
    fn default_filter_shows_active_records() {
        let filter = AttributeFilter::default();
        assert_eq!(filter.status, StatusFilter::Active);
        assert!(filter.search.is_empty());
        assert_eq!(AttributeSort::default(), AttributeSort::Name);
        assert_eq!(MAX_DESCRIPTION_CHARS, 20_000);
    }
}

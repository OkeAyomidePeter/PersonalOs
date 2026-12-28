use crate::domain::competency::CompetencySummary;
use crate::domain::enums::{KnowledgeKind, KnowledgeStatus, RelationDirection, StatusFilter};
use crate::domain::ids::EntityId;
use crate::domain::text::{MAX_NAME_CHARS, validate_required_text};
use crate::errors::ValidationError;

/// The maximum length of a user-authored relation label.
pub const MAX_RELATION_LABEL_CHARS: usize = 120;

/// A user-created knowledge item. All hierarchy and content is authored by the
/// user; no catalogue is seeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeItem {
    pub id: EntityId,
    pub title: String,
    pub kind: KnowledgeKind,
    pub description: Option<String>,
    pub body_md: Option<String>,
    pub source_uri: Option<String>,
    pub local_file_path: Option<String>,
    pub status: KnowledgeStatus,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

impl KnowledgeItem {
    pub fn validate_title(title: &str) -> Result<(), ValidationError> {
        validate_required_text("knowledge title", title, MAX_NAME_CHARS).map(|_| ())
    }

    pub fn validate_source_uri(uri: Option<&str>) -> Result<Option<String>, ValidationError> {
        crate::domain::text::validate_openable_uri("source URI", uri)
    }

    /// Self-relations are never useful. Labels are user-authored text and may
    /// describe either a symmetric or a directed link.
    pub fn validate_relation(
        source: EntityId,
        target: EntityId,
        label: &str,
    ) -> Result<(), ValidationError> {
        if source == target {
            return Err(ValidationError::Conflict {
                message: "A knowledge item cannot be related to itself.".to_owned(),
            });
        }
        validate_required_text("relation label", label, MAX_RELATION_LABEL_CHARS).map(|_| ())
    }

    /// Symmetric links are stored once in ID order so a reversed duplicate is
    /// impossible. Directed links keep the user's chosen direction.
    pub fn canonical_relation_pair(
        source: EntityId,
        target: EntityId,
        symmetric: bool,
    ) -> (EntityId, EntityId) {
        if symmetric && target < source {
            (target, source)
        } else {
            (source, target)
        }
    }

    pub const fn is_archived(&self) -> bool {
        self.status.is_archived()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewKnowledgeItem {
    pub title: String,
    pub kind: KnowledgeKind,
    pub description: Option<String>,
    pub body_md: Option<String>,
    pub source_uri: Option<String>,
    pub local_file_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateKnowledgeItem {
    pub title: String,
    pub kind: KnowledgeKind,
    pub description: Option<String>,
    pub body_md: Option<String>,
    pub source_uri: Option<String>,
    pub local_file_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeSummary {
    pub id: EntityId,
    pub title: String,
    pub kind: KnowledgeKind,
    pub description: Option<String>,
    pub status: KnowledgeStatus,
    pub linked_competency_count: i64,
    pub linked_item_count: i64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub archived_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeRelation {
    pub source_id: EntityId,
    pub target_id: EntityId,
    pub label: String,
    pub symmetric: bool,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedKnowledge {
    pub item_id: EntityId,
    pub title: String,
    pub kind: KnowledgeKind,
    pub archived: bool,
    pub label: String,
    pub symmetric: bool,
    pub direction: RelationDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeDetail {
    pub item: KnowledgeItem,
    pub related: Vec<RelatedKnowledge>,
    pub competencies: Vec<CompetencySummary>,
}

/// Search covers title and description; archived items are hidden unless asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeFilter {
    pub status: StatusFilter,
    pub kind: Option<KnowledgeKind>,
    pub search: String,
}

impl Default for KnowledgeFilter {
    fn default() -> Self {
        Self {
            status: StatusFilter::Active,
            kind: None,
            search: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KnowledgeSort {
    #[default]
    Name,
    LatestUpdate,
}

impl KnowledgeSort {
    pub const ALL: [Self; 2] = [Self::Name, Self::LatestUpdate];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name (A–Z)",
            Self::LatestUpdate => "Latest update",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::text::MAX_DESCRIPTION_CHARS;

    #[test]
    fn titles_are_required_trimmed_and_bounded() {
        assert!(KnowledgeItem::validate_title("  Attention  ").is_ok());
        assert_eq!(
            KnowledgeItem::validate_title("   "),
            Err(ValidationError::Required {
                field: "knowledge title"
            })
        );
        let too_long = "界".repeat(MAX_NAME_CHARS + 1);
        assert!(matches!(
            KnowledgeItem::validate_title(&too_long),
            Err(ValidationError::TooLong { .. })
        ));
        assert_eq!(MAX_DESCRIPTION_CHARS, 20_000);
    }

    #[test]
    fn relations_reject_self_and_blank_or_overlong_labels() {
        let id = EntityId::from_u128(1);
        assert!(KnowledgeItem::validate_relation(id, EntityId::from_u128(2), " supports ").is_ok());
        assert!(matches!(
            KnowledgeItem::validate_relation(id, id, "supports"),
            Err(ValidationError::Conflict { .. })
        ));
        assert!(matches!(
            KnowledgeItem::validate_relation(id, EntityId::from_u128(2), "  "),
            Err(ValidationError::Required { .. })
        ));
        let long = "x".repeat(MAX_RELATION_LABEL_CHARS + 1);
        assert!(matches!(
            KnowledgeItem::validate_relation(id, EntityId::from_u128(2), &long),
            Err(ValidationError::TooLong { .. })
        ));
    }

    #[test]
    fn symmetric_pairs_are_canonical_but_directed_pairs_keep_direction() {
        let low = EntityId::from_u128(1);
        let high = EntityId::from_u128(2);
        assert_eq!(
            KnowledgeItem::canonical_relation_pair(high, low, true),
            (low, high)
        );
        assert_eq!(
            KnowledgeItem::canonical_relation_pair(low, high, true),
            (low, high)
        );
        assert_eq!(
            KnowledgeItem::canonical_relation_pair(high, low, false),
            (high, low)
        );
    }

    #[test]
    fn only_openable_http_sources_are_accepted() {
        assert_eq!(
            KnowledgeItem::validate_source_uri(Some("https://example.org/x")),
            Ok(Some("https://example.org/x".to_owned()))
        );
        assert_eq!(KnowledgeItem::validate_source_uri(None), Ok(None));
        assert!(KnowledgeItem::validate_source_uri(Some("mailto:me@example.org")).is_err());
    }

    #[test]
    fn default_filter_hides_archived_items_and_all_kinds() {
        let filter = KnowledgeFilter::default();
        assert_eq!(filter.status, StatusFilter::Active);
        assert_eq!(filter.kind, None);
        assert!(filter.search.is_empty());
        assert_eq!(KnowledgeSort::default(), KnowledgeSort::Name);
    }
}

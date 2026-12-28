use rusqlite::{Connection, params};

use crate::domain::ids::EntityId;
use crate::errors::AppError;
use crate::storage::connection::map_sqlite_error;
use crate::storage::repositories::parse_entity_id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SearchEntityType {
    Attribute,
    Competency,
    KnowledgeItem,
    Technique,
    Objective,
    Project,
    Review,
}

impl SearchEntityType {
    pub const ALL: [Self; 7] = [
        Self::Attribute,
        Self::Competency,
        Self::KnowledgeItem,
        Self::Technique,
        Self::Objective,
        Self::Project,
        Self::Review,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Attribute => "Attribute",
            Self::Competency => "Competency",
            Self::KnowledgeItem => "Knowledge",
            Self::Technique => "Technique",
            Self::Objective => "Objective",
            Self::Project => "Project",
            Self::Review => "Review",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub entity_type: SearchEntityType,
    pub id: EntityId,
    pub title: String,
    pub subtitle: Option<String>,
    pub is_archived: bool,
}

pub fn escape_like_pattern(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len() + 2);
    escaped.push('%');
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped.push('%');
    escaped
}

pub fn search_records(
    connection: &Connection,
    query: &str,
    entity_types: &[SearchEntityType],
    include_archived: bool,
    limit: usize,
) -> Result<Vec<SearchHit>, AppError> {
    let trimmed = query.trim();
    if trimmed.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }

    let pattern = escape_like_pattern(trimmed);
    let types = if entity_types.is_empty() {
        SearchEntityType::ALL.as_slice()
    } else {
        entity_types
    };
    let per_limit = limit.min(200);
    let mut hits = Vec::new();

    for &entity_type in types {
        let mut batch = query_entity(
            connection,
            entity_type,
            &pattern,
            include_archived,
            per_limit,
        )?;
        hits.append(&mut batch);
    }

    hits.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.entity_type.cmp(&b.entity_type))
            .then_with(|| a.id.cmp(&b.id))
    });
    hits.truncate(per_limit);
    Ok(hits)
}

fn query_entity(
    connection: &Connection,
    entity_type: SearchEntityType,
    pattern: &str,
    include_archived: bool,
    limit: usize,
) -> Result<Vec<SearchHit>, AppError> {
    let limit_i64 = i64::try_from(limit).unwrap_or(200);
    let (sql, entity_name) = match entity_type {
        SearchEntityType::Attribute => (
            if include_archived {
                "SELECT id, name, status, CASE WHEN status = 'archived' THEN 1 ELSE 0 END \
                 FROM attributes WHERE lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            } else {
                "SELECT id, name, status, 0 FROM attributes \
                 WHERE status <> 'archived' AND lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            },
            "attribute",
        ),
        SearchEntityType::Competency => (
            if include_archived {
                "SELECT id, name, status, CASE WHEN status = 'archived' THEN 1 ELSE 0 END \
                 FROM competencies WHERE lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            } else {
                "SELECT id, name, status, 0 FROM competencies \
                 WHERE status <> 'archived' AND lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            },
            "competency",
        ),
        SearchEntityType::KnowledgeItem => (
            if include_archived {
                "SELECT id, title, kind, CASE WHEN status = 'archived' THEN 1 ELSE 0 END \
                 FROM knowledge_items WHERE lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            } else {
                "SELECT id, title, kind, 0 FROM knowledge_items \
                 WHERE status <> 'archived' AND lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            },
            "knowledge_item",
        ),
        SearchEntityType::Technique => (
            if include_archived {
                "SELECT id, name, status, CASE WHEN status IN ('rejected','retired') THEN 1 ELSE 0 END \
                 FROM techniques WHERE lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            } else {
                "SELECT id, name, status, 0 FROM techniques \
                 WHERE status NOT IN ('rejected','retired') AND lower(name) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY name ASC LIMIT ?2"
            },
            "technique",
        ),
        SearchEntityType::Objective => (
            if include_archived {
                "SELECT id, title, status, CASE WHEN status = 'archived' THEN 1 ELSE 0 END \
                 FROM objectives WHERE lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            } else {
                "SELECT id, title, status, 0 FROM objectives \
                 WHERE status <> 'archived' AND lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            },
            "objective",
        ),
        SearchEntityType::Project => (
            if include_archived {
                "SELECT id, title, status, CASE WHEN status = 'archived' THEN 1 ELSE 0 END \
                 FROM projects WHERE lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            } else {
                "SELECT id, title, status, 0 FROM projects \
                 WHERE status <> 'archived' AND lower(title) LIKE lower(?1) ESCAPE '\\' \
                 ORDER BY title ASC LIMIT ?2"
            },
            "project",
        ),
        SearchEntityType::Review => (
            "SELECT id, title, review_type || ' · ' || review_date, 0 FROM reviews \
             WHERE lower(title) LIKE lower(?1) ESCAPE '\\' \
             ORDER BY review_date DESC, created_at_ms DESC LIMIT ?2",
            "review",
        ),
    };

    let mut stmt = connection.prepare(sql).map_err(map_sqlite_error)?;
    let rows = stmt
        .query_map(params![pattern, limit_i64], |row| {
            let id_raw: String = row.get(0)?;
            let title: String = row.get(1)?;
            let subtitle: Option<String> = row.get(2)?;
            let archived_flag: i64 = row.get(3)?;
            Ok((id_raw, title, subtitle, archived_flag != 0))
        })
        .map_err(map_sqlite_error)?;

    let mut out = Vec::new();
    for row in rows {
        let (id_raw, title, subtitle, is_archived) = row.map_err(map_sqlite_error)?;
        out.push(SearchHit {
            entity_type,
            id: parse_entity_id(&id_raw, entity_name)?,
            title,
            subtitle,
            is_archived,
        });
    }
    Ok(out)
}

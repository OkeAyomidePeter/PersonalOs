pub mod assessment_repo;
pub mod attribute_repo;
pub mod competency_repo;
pub mod engagement_repo;
pub mod evidence_repo;
pub mod knowledge_repo;
pub mod objective_repo;
pub mod progression_repo;
pub mod project_repo;
pub mod review_repo;
pub mod search_repo;
pub mod settings_repo;
pub mod technique_repo;

use crate::domain::ids::EntityId;
use crate::errors::{AppError, DataFormatError};

pub(crate) fn entity_id_to_db(id: EntityId) -> String {
    id.to_string()
}

pub(crate) fn parse_entity_id(value: &str, entity: &'static str) -> Result<EntityId, AppError> {
    uuid::Uuid::parse_str(value).map_err(|_| {
        DataFormatError::MalformedRecord {
            message: format!("{entity} has an identifier that is not a UUID"),
        }
        .into()
    })
}

pub(crate) fn to_sql_error(error: AppError) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_ids_round_trip_through_storage_text() {
        let id = EntityId::from_u128(42);
        let stored = entity_id_to_db(id);
        assert_eq!(parse_entity_id(&stored, "test").expect("valid id"), id);
    }

    #[test]
    fn malformed_identifiers_are_data_errors() {
        assert!(matches!(
            parse_entity_id("not-a-uuid", "test"),
            Err(AppError::DataFormat(
                DataFormatError::MalformedRecord { .. }
            ))
        ));
    }
}

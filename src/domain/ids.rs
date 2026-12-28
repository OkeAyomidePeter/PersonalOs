/// Stable identifier for every user-created record.
pub type EntityId = uuid::Uuid;

/// Generate a locally unique identifier. UUIDv4 is sufficient because all
/// records belong to one local installation.
pub fn new_entity_id() -> EntityId {
    uuid::Uuid::new_v4()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_valid_and_distinct() {
        let first = new_entity_id();
        let second = new_entity_id();
        assert_ne!(first, second);
        assert_eq!(
            uuid::Uuid::parse_str(&first.to_string()).expect("valid uuid"),
            first
        );
    }
}

use crate::domain::text;
use crate::errors::ValidationError;

/// Validate and trim a required text field at a service boundary.
pub fn validate_required_text(
    field: &'static str,
    value: &str,
    max_chars: usize,
) -> Result<String, ValidationError> {
    text::validate_required_text(field, value, max_chars)
}

/// Validate and trim an optional text field. Blank input becomes `None`.
pub fn validate_optional_text(
    field: &'static str,
    value: Option<&str>,
    max_chars: usize,
) -> Result<Option<String>, ValidationError> {
    text::validate_optional_text(field, value, max_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_validation_matches_domain_text_rules() {
        assert_eq!(
            validate_required_text("name", "  Hello  ", 10).expect("valid"),
            "Hello"
        );
        assert_eq!(
            validate_optional_text("description", Some("  "), 10).expect("blank"),
            None
        );
        assert!(validate_required_text("name", "   ", 10).is_err());
    }
}

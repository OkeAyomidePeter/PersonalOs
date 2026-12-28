use crate::errors::ValidationError;

/// User-visible names and titles are intentionally bounded so the UI and lists
/// stay readable and storage cannot grow without limit.
pub const MAX_NAME_CHARS: usize = 200;

/// Long-form descriptions are bounded but generous.
pub const MAX_DESCRIPTION_CHARS: usize = 20_000;

/// Trim a required text value and validate its character count. The returned
/// value is what should be persisted.
pub fn validate_required_text(
    field: &'static str,
    value: &str,
    max_chars: usize,
) -> Result<String, ValidationError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Required { field });
    }
    let actual_chars = trimmed.chars().count();
    if actual_chars > max_chars {
        return Err(ValidationError::TooLong {
            field,
            max_chars,
            actual_chars,
        });
    }
    Ok(trimmed.to_owned())
}

/// Trim an optional text value. Empty values become `None`, never an empty
/// string, so absence has a single representation.
pub fn validate_optional_text(
    field: &'static str,
    value: Option<&str>,
    max_chars: usize,
) -> Result<Option<String>, ValidationError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let actual_chars = trimmed.chars().count();
    if actual_chars > max_chars {
        return Err(ValidationError::TooLong {
            field,
            max_chars,
            actual_chars,
        });
    }
    Ok(Some(trimmed.to_owned()))
}

/// Validate a URI that the UI is allowed to open. Only absolute http(s) URLs
/// with a host are accepted; everything else stays plain text in other fields
/// and is never opened automatically.
pub fn validate_openable_uri(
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
    let invalid = || ValidationError::InvalidFormat {
        field,
        reason: "use an absolute http:// or https:// address".to_owned(),
    };
    if trimmed.chars().any(char::is_whitespace) {
        return Err(invalid());
    }
    let Some((scheme, remainder)) = trimmed.split_once("://") else {
        return Err(invalid());
    };
    if scheme != "http" && scheme != "https" {
        return Err(invalid());
    }
    let host = remainder.split(['/', '?', '#', ':']).next().unwrap_or("");
    if host.is_empty() {
        return Err(invalid());
    }
    Ok(Some(trimmed.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_text_is_trimmed_and_rejects_whitespace_only() {
        assert_eq!(
            validate_required_text("name", "  Capability  ", MAX_NAME_CHARS).expect("valid name"),
            "Capability"
        );
        assert_eq!(
            validate_required_text("name", "   \t\n ", MAX_NAME_CHARS),
            Err(ValidationError::Required { field: "name" })
        );
    }

    #[test]
    fn required_text_counts_unicode_characters_not_bytes() {
        let exactly_max = "é".repeat(MAX_NAME_CHARS);
        assert!(validate_required_text("name", &exactly_max, MAX_NAME_CHARS).is_ok());

        let too_long = "é".repeat(MAX_NAME_CHARS + 1);
        assert_eq!(
            validate_required_text("name", &too_long, MAX_NAME_CHARS),
            Err(ValidationError::TooLong {
                field: "name",
                max_chars: MAX_NAME_CHARS,
                actual_chars: MAX_NAME_CHARS + 1,
            })
        );
    }

    #[test]
    fn optional_text_maps_blank_to_none_and_preserves_inner_spacing() {
        assert_eq!(
            validate_optional_text("description", Some("  keep   inner spacing  "), 20)
                .expect("valid description"),
            Some("keep   inner spacing".to_owned())
        );
        assert_eq!(
            validate_optional_text("description", Some("  "), 20).expect("blank description"),
            None
        );
        assert_eq!(
            validate_optional_text("description", None, 20).expect("missing description"),
            None
        );
    }

    #[test]
    fn optional_text_rejects_overlong_values_without_truncating() {
        let too_long = "x".repeat(21);
        assert_eq!(
            validate_optional_text("description", Some(&too_long), 20),
            Err(ValidationError::TooLong {
                field: "description",
                max_chars: 20,
                actual_chars: 21,
            })
        );
    }

    #[test]
    fn openable_uris_accept_only_http_and_https_with_a_host() {
        assert_eq!(
            validate_openable_uri("source", Some("  https://example.com/a  ")).expect("https"),
            Some("https://example.com/a".to_owned())
        );
        assert_eq!(
            validate_openable_uri("source", Some("http://localhost:8080")).expect("http"),
            Some("http://localhost:8080".to_owned())
        );
        assert_eq!(
            validate_openable_uri("source", Some("  ")).expect("blank"),
            None
        );
        assert!(validate_openable_uri("source", Some("javascript:alert(1)")).is_err());
        assert!(validate_openable_uri("source", Some("ftp://example.com")).is_err());
        assert!(validate_openable_uri("source", Some("https://")).is_err());
        assert!(validate_openable_uri("source", Some("https://exa mple.com")).is_err());
    }
}

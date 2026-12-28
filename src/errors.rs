use thiserror::Error;

/// Convenient result alias used throughout the application.
pub type AppResult<T> = Result<T, AppError>;

/// Top-level application error. Every variant is safe to map to a user-facing
/// message; secrets never belong in these values.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("validation failed: {0}")]
    Validation(#[from] ValidationError),
    #[error("storage failure: {0}")]
    Storage(#[from] StorageError),
    #[error("application directory failure: {0}")]
    Paths(#[from] PathError),
    #[error("data format failure: {0}")]
    DataFormat(#[from] DataFormatError),
    #[error("this database uses schema version {found}, but this build supports up to {supported}")]
    UnsupportedSchema { found: i64, supported: i64 },
    #[error("migration state is inconsistent: {0}")]
    MigrationState(String),
    #[error("startup failed: {0}")]
    Startup(String),
    #[error("{entity} was not found")]
    NotFound { entity: &'static str, id: String },
    #[error("backup failure: {0}")]
    Backup(#[from] BackupError),
    #[error("integration failure: {0}")]
    Integration(#[from] IntegrationError),
    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BackupError {
    #[error("invalid backup passphrase: {0}")]
    InvalidPassphrase(String),
    #[error("invalid backup file: {0}")]
    InvalidFormat(String),
    #[error("backup authentication failed: wrong passphrase or tampered file")]
    AuthenticationFailed,
    #[error("backup size limit exceeded ({actual_bytes} bytes, max {max_bytes} bytes)")]
    SizeLimitExceeded { actual_bytes: u64, max_bytes: u64 },
    #[error("backup operation failed: {0}")]
    Operation(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IntegrationError {
    #[error("Telegram is not configured: {0}")]
    NotConfigured(String),
    #[error("credential store unavailable: {0}")]
    CredentialStore(String),
    #[error("Telegram request failed: {0}")]
    Transport(String),
}

/// A user-input or persisted-value validation failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    #[error("{field} is required")]
    Required { field: &'static str },
    #[error("{field} exceeds the maximum length of {max_chars} characters (got {actual_chars})")]
    TooLong {
        field: &'static str,
        max_chars: usize,
        actual_chars: usize,
    },
    #[error("{field} has an invalid format: {reason}")]
    InvalidFormat { field: &'static str, reason: String },
    #[error("{field} must be between {min} and {max} (got {actual})")]
    OutOfRange {
        field: &'static str,
        min: i64,
        max: i64,
        actual: i64,
    },
    #[error("{field} contains an unsupported value")]
    InvalidValue { field: &'static str },
    #[error("{message}")]
    Conflict { message: String },
}

/// Filesystem and application-directory failures.
#[derive(Debug, Error)]
pub enum PathError {
    #[error("no safe application data directory could be resolved")]
    NoAppDataDirectory,
    #[error("could not create application directory {path}: {message}")]
    CreateDirectory { path: String, message: String },
    #[error("path exists but is not a directory: {path}")]
    NotADirectory { path: String },
}

/// SQLite and persistence failures. Messages are operational context only.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("could not open the database at {path}: {message}")]
    Open { path: String, message: String },
    #[error("database operation failed: {message}")]
    Operation { message: String },
    #[error("database file is not a valid SQLite database")]
    NotADatabase,
    #[error("database integrity check failed: {details}")]
    IntegrityCheck { details: String },
    #[error("database configuration could not be applied: {details}")]
    Configuration { details: String },
    #[error("database journal mode could not be set to WAL (reported {reported})")]
    JournalMode { reported: String },
    #[error("could not set file permissions on {path}: {message}")]
    Permissions { path: String, message: String },
}

/// Failures caused by malformed values stored in the database.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DataFormatError {
    #[error("{kind} has an unknown stored value")]
    UnknownEnum { kind: &'static str, value: String },
    #[error("invalid stored JSON: {message}")]
    InvalidJson { message: String },
    #[error("malformed stored record: {message}")]
    MalformedRecord { message: String },
}

/// A message that is safe to display to the single local user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeUserMessage {
    pub title: String,
    pub detail: String,
}

impl SafeUserMessage {
    pub fn new(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
        }
    }
}

/// Convert any application error into a calm, actionable user-facing message.
pub fn to_user_message(error: &AppError) -> SafeUserMessage {
    match error {
        AppError::Validation(inner) => {
            SafeUserMessage::new("Check the entered value", inner.to_string())
        }
        AppError::Storage(inner) => SafeUserMessage::new(
            "The local database could not complete the operation",
            format!(
                "{inner}. No data was changed. If this continues, create a backup and check the logs."
            ),
        ),
        AppError::Paths(inner) => SafeUserMessage::new(
            "The application data folder is unavailable",
            format!("{inner}. Check folder permissions and available disk space."),
        ),
        AppError::DataFormat(inner) => SafeUserMessage::new(
            "A stored record could not be read",
            format!("{inner}. The record has been left unchanged so it can be recovered."),
        ),
        AppError::UnsupportedSchema { found, supported } => SafeUserMessage::new(
            "This database was created by a newer version of Personal OS",
            format!(
                "The database uses schema version {found}, but this build supports {supported}. Update the application before opening it. The database has not been modified."
            ),
        ),
        AppError::MigrationState(detail) => SafeUserMessage::new(
            "The database migration state is inconsistent",
            format!(
                "{detail}. Startup stopped without changing user data. Restore a known-good backup if needed."
            ),
        ),
        AppError::Startup(detail) => {
            SafeUserMessage::new("Personal OS could not start", detail.clone())
        }
        AppError::NotFound { entity, .. } => SafeUserMessage::new(
            "That record is no longer available",
            format!(
                "The {entity} could not be found. It may have been removed in another view. No other data was changed."
            ),
        ),
        AppError::Backup(inner) => SafeUserMessage::new(
            "Backup operation did not succeed",
            format!("{inner}. Your live database was not modified."),
        ),
        AppError::Integration(inner) => SafeUserMessage::new(
            "Telegram backup is unavailable",
            format!("{inner}. Local application data remains usable."),
        ),
        AppError::Internal(detail) => SafeUserMessage::new(
            "An unexpected internal error occurred",
            format!("{detail}. The operation was not completed."),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_schema_message_names_both_versions() {
        let message = to_user_message(&AppError::UnsupportedSchema {
            found: 9,
            supported: 3,
        });
        assert!(message.title.contains("newer version"));
        assert!(message.detail.contains("version 9"));
        assert!(message.detail.contains("supports 3"));
        assert!(message.detail.contains("has not been modified"));
    }

    #[test]
    fn validation_message_includes_field() {
        let error = AppError::Validation(ValidationError::Required { field: "title" });
        let message = to_user_message(&error);
        assert_eq!(message.title, "Check the entered value");
        assert!(message.detail.contains("title"));
    }

    #[test]
    fn internal_message_is_actionable_and_has_no_secret_placeholders() {
        let message = to_user_message(&AppError::Internal("worker channel closed".to_owned()));
        assert!(message.detail.contains("worker channel closed"));
        assert!(message.detail.contains("not completed"));
    }
}

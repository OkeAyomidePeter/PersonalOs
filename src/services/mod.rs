pub mod assessment_service;
pub mod attribute_service;
pub mod competency_service;
pub mod engagement_service;
pub mod evidence_service;
pub mod knowledge_service;
pub mod map_service;
pub mod objective_service;
pub mod progression_service;
pub mod project_service;
pub mod review_service;
pub mod search_service;
pub mod settings_service;
pub mod technique_service;
pub mod time_horizon_service;
pub mod validation;

use std::path::Path;

use rusqlite::Connection;

/// Opaque service execution context passed from the application shell to UI
/// modules so UI code never imports `rusqlite::Connection` directly.
pub struct ServiceContext<'a> {
    connection: &'a mut Connection,
}

impl<'a> ServiceContext<'a> {
    pub fn new(connection: &'a mut Connection) -> Self {
        Self { connection }
    }

    pub(crate) fn db(&self) -> &Connection {
        self.connection
    }

    pub(crate) fn db_mut(&mut self) -> &mut Connection {
        self.connection
    }
}

/// A successful service call plus non-blocking warnings the UI should show.
/// Warnings never hide a saved value: broken file references and unusual but
/// valid dates remain visible so the user can repair them later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceOutcome<T> {
    pub value: T,
    pub warnings: Vec<String>,
}

impl<T> ServiceOutcome<T> {
    pub fn new(value: T, warnings: Vec<String>) -> Self {
        Self { value, warnings }
    }

    pub fn plain(value: T) -> Self {
        Self::new(value, Vec::new())
    }

    /// Add a warning only when a local file reference is set but missing.
    pub fn warn_if_missing_file(value: T, path: Option<&str>) -> Self {
        let warnings = path
            .filter(|path| !path.trim().is_empty() && !Path::new(path).exists())
            .map(|path| format!("The local file '{path}' is missing. The reference was kept."))
            .into_iter()
            .collect();
        Self::new(value, warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcomes_carry_only_relevant_warnings() {
        let plain = ServiceOutcome::plain(1);
        assert_eq!(plain.value, 1);
        assert!(plain.warnings.is_empty());

        let warned = ServiceOutcome::warn_if_missing_file(2, Some("/no/such/file.md"));
        assert_eq!(warned.value, 2);
        assert_eq!(warned.warnings.len(), 1);
        assert!(warned.warnings[0].contains("missing"));

        assert!(
            ServiceOutcome::warn_if_missing_file(3, None)
                .warnings
                .is_empty()
        );
    }
}

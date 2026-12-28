use crate::domain::settings::AppSettings;
use crate::storage::paths::AppDirs;
use crate::ui::capabilities::CapabilitiesUi;
use crate::ui::development::DevelopmentUi;
use crate::ui::engagement::EngagementUi;
use crate::ui::history::HistoryUi;
use crate::ui::knowledge::KnowledgeUi;
use crate::ui::navigation::Page;
use crate::ui::onboarding::OnboardingUi;
use crate::ui::settings::SettingsUi;
use crate::ui::techniques::TechniquesUi;
use crate::ui::time_horizon::TimeHorizonUi;

/// Transient UI state only. Authoritative entity values live in SQLite.
#[derive(Debug, Clone)]
pub struct AppState {
    pub current_page: Page,
    pub settings: AppSettings,
    pub data_dirs: Option<AppDirs>,
    pub startup_warnings: Vec<String>,
    pub quick_add_open: bool,
    pub quick_add_pick_competency: bool,
    pub search_open: bool,
    pub search_query: String,
    pub search_include_archived: bool,
    pub time_horizon_open: bool,
    pub capabilities: CapabilitiesUi,
    pub knowledge: KnowledgeUi,
    pub techniques: TechniquesUi,
    pub development: DevelopmentUi,
    pub engagement: EngagementUi,
    pub history: HistoryUi,
    pub map: crate::ui::map::MapUi,
    pub onboarding: OnboardingUi,
    pub settings_ui: SettingsUi,
    pub time_horizon: TimeHorizonUi,
}

impl AppState {
    pub fn new(settings: AppSettings, startup_warnings: Vec<String>) -> Self {
        let settings_ui = SettingsUi::from_settings(&settings);
        let onboarding = OnboardingUi::for_settings(&settings);
        Self {
            current_page: Page::Overview,
            settings,
            data_dirs: None,
            startup_warnings,
            quick_add_open: false,
            quick_add_pick_competency: false,
            search_open: false,
            search_query: String::new(),
            search_include_archived: false,
            time_horizon_open: false,
            capabilities: CapabilitiesUi::default(),
            knowledge: KnowledgeUi::default(),
            techniques: TechniquesUi::default(),
            development: DevelopmentUi::default(),
            engagement: EngagementUi::default(),
            history: HistoryUi::default(),
            map: crate::ui::map::MapUi::default(),
            onboarding,
            settings_ui,
            time_horizon: TimeHorizonUi::default(),
        }
    }

    pub fn with_data_dirs(mut self, dirs: AppDirs) -> Self {
        self.data_dirs = Some(dirs);
        self
    }

    /// Navigate to a page. Selecting the current page is a no-op.
    pub fn navigate_to(&mut self, page: Page) {
        if self.current_page != page {
            self.current_page = page;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::settings::default_settings;

    #[test]
    fn starts_on_overview_with_settings() {
        let state = AppState::new(default_settings(1), Vec::new());
        assert_eq!(state.current_page, Page::Overview);
        assert!(state.startup_warnings.is_empty());
    }

    #[test]
    fn navigation_changes_page_and_repeats_are_no_ops() {
        let mut state = AppState::new(default_settings(1), Vec::new());
        state.navigate_to(Page::Knowledge);
        assert_eq!(state.current_page, Page::Knowledge);
        state.navigate_to(Page::Knowledge);
        assert_eq!(state.current_page, Page::Knowledge);
    }
}

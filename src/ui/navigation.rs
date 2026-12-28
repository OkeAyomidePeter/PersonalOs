use crate::app_state::AppState;
use crate::ui::components::buttons::nav_item_button;
use crate::ui::icons::Icon;
use crate::ui::theme::{Spacing, ThemeTokens, Typography};

/// Main navigation destinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Capabilities,
    Map,
    Knowledge,
    Techniques,
    Development,
    Engagement,
    History,
    Help,
    Settings,
}

impl Page {
    pub const ALL: [Page; 10] = [
        Page::Overview,
        Page::Capabilities,
        Page::Map,
        Page::Knowledge,
        Page::Techniques,
        Page::Development,
        Page::Engagement,
        Page::History,
        Page::Help,
        Page::Settings,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Page::Overview => "Home",
            Page::Capabilities => crate::ui::labels::SKILLS,
            Page::Map => "Map",
            Page::Knowledge => "Knowledge",
            Page::Techniques => crate::ui::labels::METHODS,
            Page::Development => "Projects",
            Page::Engagement => "Engagement",
            Page::History => "History",
            Page::Help => "Help",
            Page::Settings => "Settings",
        }
    }

    pub const fn icon(self) -> Icon {
        match self {
            Page::Overview => Icon::Overview,
            Page::Capabilities => Icon::Capabilities,
            Page::Map => Icon::Map,
            Page::Knowledge => Icon::Knowledge,
            Page::Techniques => Icon::Techniques,
            Page::Development => Icon::Development,
            Page::Engagement => Icon::Engagement,
            Page::History => Icon::History,
            Page::Help => Icon::Help,
            Page::Settings => Icon::Settings,
        }
    }

    pub const fn empty_state(self) -> &'static str {
        match self {
            Page::Overview => "Records you create will appear here.",
            Page::Capabilities => "No attributes or competencies yet.",
            Page::Map => "Links between your records create the map.",
            Page::Knowledge => "No knowledge items yet.",
            Page::Techniques => "No techniques yet.",
            Page::Development => "No assessments, evidence, objectives or projects yet.",
            Page::Engagement => "No engagement sessions yet.",
            Page::History => "No reviews or recorded history yet.",
            Page::Help => "Concepts and guidance for Personal OS.",
            Page::Settings => "Application preferences are stored locally.",
        }
    }
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    state: &mut AppState,
    collapsed: bool,
    tokens: ThemeTokens,
) {
    ui.add_space(Spacing::SM);
    if !collapsed {
        ui.horizontal(|ui| {
            ui.add_space(Spacing::SM);
            ui.label(Typography::section_heading("PERSONAL OS", tokens));
        });
    }
    ui.add_space(Spacing::MD);

    let primary = [Page::Overview, Page::Capabilities, Page::Map, Page::History];
    for page in primary {
        let selected = state.current_page == page;
        if nav_item_button(
            ui,
            page.icon(),
            page.label(),
            selected,
            collapsed,
            state.settings.accent,
            tokens,
        )
        .clicked()
        {
            state.navigate_to(page);
        }
        ui.add_space(3.0);
    }

    ui.add_space(Spacing::SM);
    ui.separator();
    ui.add_space(Spacing::SM);

    let secondary = [
        Page::Knowledge,
        Page::Techniques,
        Page::Development,
        Page::Engagement,
        Page::Help,
        Page::Settings,
    ];
    for page in secondary {
        let selected = state.current_page == page;
        if nav_item_button(
            ui,
            page.icon(),
            page.label(),
            selected,
            collapsed,
            state.settings.accent,
            tokens,
        )
        .clicked()
        {
            state.navigate_to(page);
        }
        ui.add_space(3.0);
    }
}

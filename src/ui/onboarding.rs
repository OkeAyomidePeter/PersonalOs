use crate::domain::settings::AppSettings;
use crate::infrastructure::clock::SystemClock;
use crate::services::{ServiceContext, settings_service};
use crate::ui::components::buttons::{ghost_button, primary_button, secondary_button};
use crate::ui::theme::{Radii, Spacing, ThemeTokens, Typography, to_color32};

pub const ONBOARDING_STEPS: &[(&str, &str)] = &[
    (
        "Welcome to Personal OS",
        "Personal OS is a quiet personal notebook for tracking what you can actually do over months and years. Everything you write stays on your own computer—nothing is shared, and nothing is pre-filled for you.",
    ),
    (
        "The Development Model",
        "You decide what matters to you; Personal OS keeps it organised. Broad Strength areas group your specific Skills, supported by Knowledge you collect, Methods you practice, and real Proof of what you've done.",
    ),
    (
        "Strength Areas & Skills",
        "A Strength area is a broad part of your life—like Cooking & Home or Clear Communication. A Skill is something specific you can practice and demonstrate, such as cooking everyday meals. One skill can belong to more than one strength area.",
    ),
    (
        "Knowledge & Methods",
        "Knowledge holds subjects, ideas, books, and personal notes that support your skills. Methods are practical habits or routines you try out—marking them as Proposed, Testing, Adopted, Rejected, or Retired as you learn what works.",
    ),
    (
        "Assessments & Proof",
        "For each skill, you can write down what good looks like, record a First guess, or log a Shown in practice rating (levels 1–5) backed by real Proof like notes, photos, or measurements. Only demonstrated ratings set your skill level.",
    ),
    (
        "Objectives & Projects",
        "Objectives capture outcomes you're aiming for. Projects are larger pieces of work where you put skills and knowledge into practice—like cooking dinner for a month or building a bookshelf.",
    ),
    (
        "Progress & XP",
        "XP is an optional activity counter for finished projects, sessions, trials, reviews, and assessments. It never raises your skill level, and you can hide it anytime in Settings.",
    ),
    (
        "IN-CUP & Time Horizon",
        "IN-CUP (Interest, Novelty, Challenge, Urgency, Passion) helps you notice what makes it easier to start focused work. Time Horizon opens a separate window showing the year's days so far and how much of the year remains.",
    ),
    (
        "You're Ready",
        "Your notebook starts completely blank so you can build it around your own life. You can reopen this guide anytime from Help or Settings.",
    ),
];

#[derive(Debug, Clone, Default)]
pub struct OnboardingUi {
    pub open: bool,
    pub step: usize,
}

impl OnboardingUi {
    pub fn for_settings(settings: &AppSettings) -> Self {
        Self {
            open: !settings.onboarding_completed,
            step: 0,
        }
    }

    pub fn restart(&mut self) {
        self.step = 0;
        self.open = true;
    }
}

pub fn render_onboarding_modal(
    ctx: &egui::Context,
    ui_state: &mut OnboardingUi,
    settings: &mut AppSettings,
    services: &mut ServiceContext<'_>,
    tokens: ThemeTokens,
) {
    if !ui_state.open {
        return;
    }

    let total = ONBOARDING_STEPS.len();
    let idx = ui_state.step.min(total - 1);
    let (title, body) = ONBOARDING_STEPS[idx];
    let accent_c = to_color32(settings.accent);

    egui::Window::new("Getting Started with Personal OS")
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(
            egui::Frame::new()
                .fill(tokens.surface)
                .corner_radius(egui::CornerRadius::same(Radii::LG))
                .stroke(egui::Stroke::new(1.0, tokens.border_strong))
                .inner_margin(egui::Margin::same(24)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("Step {} of {total}", idx + 1))
                        .small()
                        .color(accent_c)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ghost_button(ui, "Skip", tokens).clicked() {
                        complete_onboarding(ui_state, settings, services);
                    }
                });
            });

            // Subtle progress bar
            let fraction = (idx + 1) as f32 / total as f32;
            let (bar_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(bar_rect, 2.0, tokens.surface_subtle);
            let fill_rect = egui::Rect::from_min_size(
                bar_rect.min,
                egui::vec2(bar_rect.width() * fraction, bar_rect.height()),
            );
            ui.painter().rect_filled(fill_rect, 2.0, accent_c);

            ui.add_space(Spacing::LG);
            ui.label(Typography::page_title(title, tokens));
            ui.add_space(Spacing::SM);
            ui.label(egui::RichText::new(body).color(tokens.text_primary));
            ui.add_space(Spacing::XL);

            ui.horizontal(|ui| {
                if idx > 0 && secondary_button(ui, "Back", tokens).clicked() {
                    ui_state.step = idx.saturating_sub(1);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if idx + 1 < total {
                        if primary_button(ui, "Continue", settings.accent).clicked() {
                            ui_state.step = idx + 1;
                        }
                    } else if primary_button(ui, "Finish", settings.accent).clicked() {
                        complete_onboarding(ui_state, settings, services);
                    }
                });
            });
        });
}

fn complete_onboarding(
    ui_state: &mut OnboardingUi,
    settings: &mut AppSettings,
    services: &mut ServiceContext<'_>,
) {
    ui_state.open = false;
    if let Ok(updated) =
        settings_service::set_onboarding_completed(services.db(), true, &SystemClock)
    {
        *settings = updated;
    } else {
        settings.onboarding_completed = true;
    }
}

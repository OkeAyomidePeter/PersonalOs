use crate::domain::ids::EntityId;
use crate::errors::{AppError, to_user_message};
use crate::ui::theme::ThemeTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackTone {
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Feedback {
    pub tone: FeedbackTone,
    pub message: String,
}

impl Feedback {
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            tone: FeedbackTone::Success,
            message: message.into(),
        }
    }

    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            tone: FeedbackTone::Error,
            message: message.into(),
        }
    }

    pub fn error(error: &AppError) -> Self {
        let message = to_user_message(error);
        Self {
            tone: FeedbackTone::Error,
            message: format!("{}: {}", message.title, message.detail),
        }
    }

    pub fn apply<T>(
        slot: &mut Option<Self>,
        result: Result<T, AppError>,
        success_message: impl Into<String>,
    ) -> Option<T> {
        match result {
            Ok(value) => {
                *slot = Some(Self::success(success_message));
                Some(value)
            }
            Err(error) => {
                *slot = Some(Self::error(&error));
                None
            }
        }
    }
}

/// Render a dismissible message. Callers own the slot so warnings can be
/// replaced by later successes without leaking transient state.
pub fn render_feedback(ui: &mut egui::Ui, slot: &mut Option<Feedback>, tokens: ThemeTokens) {
    let Some(feedback) = slot.clone() else {
        return;
    };
    let accent = match feedback.tone {
        FeedbackTone::Success => tokens.success,
        FeedbackTone::Error => tokens.danger,
    };
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(egui::CornerRadius::same(9))
        .stroke(egui::Stroke::new(1.0, accent))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&feedback.message).color(tokens.text_primary));
                if ui.button("Dismiss message").clicked() {
                    *slot = None;
                }
            });
        });
    ui.add_space(12.0);
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: EntityId,
    pub name: String,
    pub archived: bool,
}

pub fn status_badge(ui: &mut egui::Ui, label: &str, muted: bool, tokens: ThemeTokens) {
    let color = if muted {
        tokens.warning
    } else {
        tokens.success
    };
    egui::Frame::new()
        .fill(tokens.surface_raised)
        .corner_radius(egui::CornerRadius::same(6))
        .stroke(egui::Stroke::new(1.0, color))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(label).small().color(color));
        });
}

pub fn format_date_utc(timestamp_ms: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(timestamp_ms)
        .map(|instant| instant.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "Unknown date".to_owned())
}

pub fn is_same_id(a: Option<EntityId>, b: Option<EntityId>) -> bool {
    a.zip(b).is_some_and(|(a, b)| a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feedback_converts_errors_to_safe_messages() {
        let error =
            AppError::Validation(crate::errors::ValidationError::Required { field: "title" });
        let feedback = Feedback::error(&error);
        assert_eq!(feedback.tone, FeedbackTone::Error);
        assert!(feedback.message.contains("title is required"));
    }

    #[test]
    fn unknown_timestamps_have_a_calm_fallback() {
        assert_eq!(format_date_utc(0), "1970-01-01");
        assert_eq!(format_date_utc(i64::MAX), "Unknown date");
    }
}

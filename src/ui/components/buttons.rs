use egui::{Color32, CornerRadius, Response, Stroke, Vec2};

use crate::domain::settings::RgbColor;
use crate::ui::icons::{Icon, paint_icon};
use crate::ui::theme::{
    OUTLINE_WIDTH, SHADOW_OFFSET, ThemeTokens, paint_hard_shadow, readable_on_accent, to_color32,
};

fn brutal_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    fg: Color32,
    border: Color32,
    shadow: Color32,
) -> Response {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), egui::FontId::proportional(13.5), fg);
    let padding = Vec2::new(14.0, 8.0);
    let size = Vec2::new(
        (galley.size().x + padding.x * 2.0).max(56.0),
        (galley.size().y + padding.y * 2.0).max(32.0),
    );
    let (alloc_rect, response) =
        ui.allocate_exact_size(size + Vec2::splat(SHADOW_OFFSET), egui::Sense::click());
    let base_rect = egui::Rect::from_min_size(alloc_rect.min, size);
    let pressed = response.is_pointer_button_down_on();
    let draw_rect = if pressed {
        base_rect.translate(Vec2::splat(SHADOW_OFFSET - 1.0))
    } else {
        base_rect
    };

    if ui.is_rect_visible(alloc_rect) {
        if !pressed {
            paint_hard_shadow(ui.painter(), base_rect, shadow);
        }
        ui.painter().rect(
            draw_rect,
            CornerRadius::ZERO,
            fill,
            Stroke::new(OUTLINE_WIDTH, border),
            egui::StrokeKind::Inside,
        );
        if response.has_focus() {
            ui.painter().rect_stroke(
                draw_rect.expand(2.0),
                CornerRadius::ZERO,
                Stroke::new(2.0, fg),
                egui::StrokeKind::Outside,
            );
        }
        let text_pos = egui::pos2(
            draw_rect.center().x - galley.size().x * 0.5,
            draw_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

pub fn primary_button(ui: &mut egui::Ui, label: &str, accent: RgbColor) -> Response {
    let bg = to_color32(accent);
    let fg = readable_on_accent(accent);
    let shadow = if bg.r() as u16 + bg.g() as u16 + bg.b() as u16 > 380 {
        Color32::from_rgb(0x14, 0x14, 0x14)
    } else {
        Color32::BLACK
    };
    brutal_button(ui, label, bg, fg, shadow, shadow)
}

pub fn secondary_button(ui: &mut egui::Ui, label: &str, tokens: ThemeTokens) -> Response {
    brutal_button(
        ui,
        label,
        tokens.surface,
        tokens.text_primary,
        tokens.border_strong,
        tokens.shadow,
    )
}

pub fn ghost_button(ui: &mut egui::Ui, label: &str, tokens: ThemeTokens) -> Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(tokens.text_primary))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(2.0, tokens.border_subtle))
        .corner_radius(CornerRadius::ZERO);
    ui.add(btn)
}

pub fn danger_button(ui: &mut egui::Ui, label: &str, tokens: ThemeTokens) -> Response {
    brutal_button(
        ui,
        label,
        tokens.surface,
        tokens.danger,
        tokens.danger,
        tokens.shadow,
    )
}

pub fn nav_item_button(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    selected: bool,
    collapsed: bool,
    accent: RgbColor,
    tokens: ThemeTokens,
) -> Response {
    let desired = Vec2::new(ui.available_width(), 36.0);
    let (alloc_rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    let response = if collapsed {
        response.on_hover_text_at_pointer(label)
    } else {
        response
    };
    let rect = egui::Rect::from_min_size(
        alloc_rect.min,
        Vec2::new(
            (alloc_rect.width() - SHADOW_OFFSET).max(20.0),
            alloc_rect.height() - 2.0,
        ),
    );
    let pressed = response.is_pointer_button_down_on();
    let draw_rect = if pressed {
        rect.translate(Vec2::splat(2.0))
    } else {
        rect
    };

    if ui.is_rect_visible(alloc_rect) {
        let accent_c = to_color32(accent);
        let on_accent = readable_on_accent(accent);
        if selected && !pressed {
            paint_hard_shadow(ui.painter(), rect, tokens.shadow);
        }
        let bg = if selected {
            accent_c
        } else if response.hovered() {
            tokens.surface
        } else {
            Color32::TRANSPARENT
        };
        let border = if selected || response.hovered() || response.has_focus() {
            Stroke::new(OUTLINE_WIDTH, tokens.border_strong)
        } else {
            Stroke::NONE
        };
        ui.painter().rect(
            draw_rect,
            CornerRadius::ZERO,
            bg,
            border,
            egui::StrokeKind::Inside,
        );

        let fg = if selected {
            on_accent
        } else {
            tokens.text_primary
        };

        let icon_x = if collapsed {
            draw_rect.center().x - 8.0
        } else {
            draw_rect.min.x + 10.0
        };
        let icon_rect = egui::Rect::from_min_size(
            egui::pos2(icon_x, draw_rect.center().y - 8.0),
            Vec2::splat(16.0),
        );
        paint_icon(ui.painter(), icon_rect, icon, fg);

        if !collapsed {
            let galley =
                ui.painter()
                    .layout_no_wrap(label.to_owned(), egui::FontId::proportional(13.5), fg);
            let text_pos = egui::pos2(
                icon_rect.max.x + 10.0,
                draw_rect.center().y - galley.size().y * 0.5,
            );
            ui.painter().galley(text_pos, galley, fg);
        }
    }

    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    response
}

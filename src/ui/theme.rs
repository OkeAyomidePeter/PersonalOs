use egui::{Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Stroke, Vec2};

use crate::domain::settings::{AppSettings, RgbColor, ThemeMode};

/// Consistent spacing scale (4 px base unit).
pub struct Spacing;
impl Spacing {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const CONTENT_MAX_WIDTH: f32 = 1080.0;
    pub const HEADER_HEIGHT: f32 = 56.0;
    pub const SIDEBAR_WIDTH: f32 = 224.0;
    pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 64.0;
}

/// Consistent corner radius scale (neo-brutalist square corners).
pub struct Radii;
impl Radii {
    pub const SM: u8 = 0;
    pub const MD: u8 = 0;
    pub const LG: u8 = 0;
}

/// Central colour tokens. Screens must read these rather than hard-coding
/// colours.
#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub surface_subtle: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub shadow: Color32,
    pub panel_header: Color32,
    pub outer_border: Color32,
    pub tile_yellow: Color32,
    pub tile_mint: Color32,
    pub tile_sky: Color32,
    pub tile_pink: Color32,
    pub tile_text: Color32,
    pub danger: Color32,
    pub warning: Color32,
    pub success: Color32,
    pub info: Color32,
}

pub const DARK_TOKENS: ThemeTokens = ThemeTokens {
    bg: Color32::from_rgb(0x1D, 0x1E, 0x26),
    sidebar_bg: Color32::from_rgb(0x17, 0x18, 0x20),
    surface: Color32::from_rgb(0x2B, 0x2E, 0x3B),
    surface_raised: Color32::from_rgb(0x2B, 0x2E, 0x3B),
    surface_subtle: Color32::from_rgb(0x17, 0x18, 0x20),
    text_primary: Color32::from_rgb(0xF4, 0xEF, 0xE2),
    text_muted: Color32::from_rgb(0xB8, 0xB2, 0xA2),
    border_subtle: Color32::from_rgb(0xF4, 0xEF, 0xE2),
    border_strong: Color32::from_rgb(0xF4, 0xEF, 0xE2),
    shadow: Color32::from_rgb(0x00, 0x00, 0x00),
    panel_header: Color32::from_rgb(0x00, 0x00, 0x00),
    outer_border: Color32::from_rgb(0x10, 0x23, 0x1F),
    tile_yellow: Color32::from_rgb(0xFF, 0xD2, 0x3F),
    tile_mint: Color32::from_rgb(0x8F, 0xE3, 0xB0),
    tile_sky: Color32::from_rgb(0xA9, 0xC8, 0xFF),
    tile_pink: Color32::from_rgb(0xFF, 0xB4, 0xD0),
    tile_text: Color32::from_rgb(0x14, 0x14, 0x14),
    danger: Color32::from_rgb(0xFF, 0x7A, 0x7A),
    warning: Color32::from_rgb(0xFF, 0xD2, 0x3F),
    success: Color32::from_rgb(0x8F, 0xE3, 0xB0),
    info: Color32::from_rgb(0xA9, 0xC8, 0xFF),
};

pub const LIGHT_TOKENS: ThemeTokens = ThemeTokens {
    bg: Color32::from_rgb(0xF4, 0xEF, 0xE2),
    sidebar_bg: Color32::from_rgb(0xE7, 0xDF, 0xCA),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_raised: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_subtle: Color32::from_rgb(0xE7, 0xDF, 0xCA),
    text_primary: Color32::from_rgb(0x14, 0x14, 0x14),
    text_muted: Color32::from_rgb(0x4A, 0x4A, 0x4A),
    border_subtle: Color32::from_rgb(0x14, 0x14, 0x14),
    border_strong: Color32::from_rgb(0x14, 0x14, 0x14),
    shadow: Color32::from_rgb(0x14, 0x14, 0x14),
    panel_header: Color32::from_rgb(0x14, 0x14, 0x14),
    outer_border: Color32::from_rgb(0x3F, 0x8F, 0x8A),
    tile_yellow: Color32::from_rgb(0xFF, 0xD2, 0x3F),
    tile_mint: Color32::from_rgb(0x8F, 0xE3, 0xB0),
    tile_sky: Color32::from_rgb(0xA9, 0xC8, 0xFF),
    tile_pink: Color32::from_rgb(0xFF, 0xB4, 0xD0),
    tile_text: Color32::from_rgb(0x14, 0x14, 0x14),
    danger: Color32::from_rgb(0xB8, 0x1D, 0x24),
    warning: Color32::from_rgb(0x8C, 0x56, 0x00),
    success: Color32::from_rgb(0x19, 0x6B, 0x43),
    info: Color32::from_rgb(0x21, 0x52, 0xB8),
};

impl ThemeTokens {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => DARK_TOKENS,
            ThemeMode::Light => LIGHT_TOKENS,
        }
    }
}

pub const SHADOW_OFFSET: f32 = 4.0;
pub const OUTLINE_WIDTH: f32 = 3.0;

pub fn heading_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("PixelifySans".into()))
}

pub fn paint_hard_shadow(painter: &egui::Painter, rect: Rect, shadow: Color32) {
    let shadow_rect = rect.translate(Vec2::splat(SHADOW_OFFSET));
    painter.rect_filled(shadow_rect, CornerRadius::ZERO, shadow);
}

pub fn paint_dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let dash = 4.0_f32;
    let gap = 3.0_f32;
    let corners = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (start, end) in corners {
        let delta = end - start;
        let len = delta.length();
        if len <= f32::EPSILON {
            continue;
        }
        let dir = delta / len;
        let mut t = 0.0;
        while t < len {
            let t_end = (t + dash).min(len);
            let p0 = Pos2::new(start.x + dir.x * t, start.y + dir.y * t);
            let p1 = Pos2::new(start.x + dir.x * t_end, start.y + dir.y * t_end);
            painter.line_segment([p0, p1], stroke);
            t += dash + gap;
        }
    }
}

/// Typography helpers for consistent visual hierarchy.
pub struct Typography;
impl Typography {
    pub fn page_title(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(heading_font(24.0))
            .strong()
            .color(tokens.text_primary)
    }

    pub fn section_heading(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(heading_font(17.5))
            .strong()
            .color(tokens.text_primary)
    }

    pub fn card_title(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(heading_font(15.5))
            .strong()
            .color(tokens.text_primary)
    }

    pub fn muted(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(FontId::proportional(13.0))
            .color(tokens.text_muted)
    }

    pub fn caption(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(FontId::proportional(11.5))
            .color(tokens.text_muted)
    }

    pub fn mono(text: impl Into<String>, tokens: ThemeTokens) -> RichText {
        RichText::new(text)
            .font(FontId::monospace(12.5))
            .color(tokens.text_primary)
    }
}

pub fn to_color32(color: RgbColor) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

pub fn parse_hex_color(value: &str) -> Result<Color32, crate::errors::ValidationError> {
    Ok(to_color32(RgbColor::parse_hex(value)?))
}

/// The readable text/icon colour for content placed on an accent-filled shape.
pub fn readable_on_accent(accent: RgbColor) -> Color32 {
    to_color32(accent.readable_foreground())
}

/// Build the egui style for the given theme. Called only when the theme or
/// accent changes, not every frame.
pub fn build_theme(mode: ThemeMode, accent: RgbColor) -> egui::Style {
    let tokens = ThemeTokens::for_mode(mode);
    let accent = to_color32(accent);
    let mut visuals = match mode {
        ThemeMode::Dark => egui::Visuals::dark(),
        ThemeMode::Light => egui::Visuals::light(),
    };

    visuals.panel_fill = tokens.bg;
    visuals.window_fill = tokens.surface;
    visuals.faint_bg_color = tokens.surface_subtle;
    visuals.extreme_bg_color = tokens.surface;
    visuals.code.bg_color = tokens.surface_raised;
    visuals.code.stroke = Stroke::new(1.0, tokens.border_subtle);
    visuals.hyperlink_color = accent;
    visuals.warn_fg_color = tokens.warning;
    visuals.error_fg_color = tokens.danger;

    visuals.selection.bg_fill = accent;
    visuals.selection.stroke = Stroke::new(1.0, readable_on_accent_color(accent));

    visuals.widgets.noninteractive.bg_fill = tokens.surface;
    visuals.widgets.noninteractive.weak_bg_fill = tokens.surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(OUTLINE_WIDTH, tokens.border_strong);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.5, tokens.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::ZERO;

    visuals.widgets.inactive.bg_fill = tokens.surface_raised;
    visuals.widgets.inactive.weak_bg_fill = tokens.surface_raised;
    visuals.widgets.inactive.bg_stroke = Stroke::new(OUTLINE_WIDTH, tokens.border_strong);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.5, tokens.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;

    visuals.widgets.hovered.bg_fill = tokens.surface_subtle;
    visuals.widgets.hovered.weak_bg_fill = tokens.surface_subtle;
    visuals.widgets.hovered.bg_stroke = Stroke::new(OUTLINE_WIDTH, accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5, tokens.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;

    visuals.widgets.active.bg_fill = tokens.surface_raised;
    visuals.widgets.active.weak_bg_fill = tokens.surface_raised;
    visuals.widgets.active.bg_stroke = Stroke::new(OUTLINE_WIDTH, accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, tokens.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::ZERO;

    visuals.widgets.open = visuals.widgets.active;
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.window_stroke = Stroke::new(OUTLINE_WIDTH, tokens.border_strong);
    visuals.menu_corner_radius = CornerRadius::ZERO;

    let mut style = egui::Style {
        visuals,
        ..egui::Style::default()
    };
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 34.0;
    style.spacing.scroll.bar_width = 10.0;
    style.text_styles = [
        (egui::TextStyle::Heading, heading_font(22.0)),
        (egui::TextStyle::Body, FontId::proportional(14.0)),
        (egui::TextStyle::Monospace, FontId::monospace(13.0)),
        (egui::TextStyle::Button, FontId::proportional(13.5)),
        (egui::TextStyle::Small, FontId::proportional(11.5)),
    ]
    .into();
    style
}

pub fn install_fonts(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "AtkinsonHyperlegible".to_owned(),
        egui::FontData::from_static(include_bytes!(
            "../../assets/fonts/Atkinson_Hyperlegible/AtkinsonHyperlegible-Regular.ttf"
        ))
        .into(),
    );
    fonts.font_data.insert(
        "PixelifySans".to_owned(),
        egui::FontData::from_static(include_bytes!(
            "../../assets/fonts/Atkinson_Hyperlegible,Pixelify_Sans/Pixelify_Sans/PixelifySans-VariableFont_wght.ttf"
        ))
        .into(),
    );

    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "AtkinsonHyperlegible".to_owned());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.insert(0, "AtkinsonHyperlegible".to_owned());
    }
    fonts.families.insert(
        FontFamily::Name("PixelifySans".into()),
        vec!["PixelifySans".to_owned(), "AtkinsonHyperlegible".to_owned()],
    );
    context.set_fonts(fonts);
}

fn readable_on_accent_color(accent: Color32) -> Color32 {
    readable_on_accent(RgbColor::new(accent.r(), accent.g(), accent.b()))
}

/// Apply the current settings to an egui context.
pub fn apply_theme(context: &egui::Context, settings: &AppSettings) {
    install_fonts(context);
    let theme = match settings.theme_mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    context.set_theme(theme);
    context.set_style_of(theme, build_theme(settings.theme_mode, settings.accent));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_tokens_follow_the_specified_palettes() {
        assert_eq!(DARK_TOKENS.bg, Color32::from_rgb(0x1D, 0x1E, 0x26));
        assert_eq!(LIGHT_TOKENS.bg, Color32::from_rgb(0xF4, 0xEF, 0xE2));
        assert_eq!(LIGHT_TOKENS.surface, Color32::WHITE);
        assert_eq!(ThemeTokens::for_mode(ThemeMode::Dark).bg, DARK_TOKENS.bg);
        assert_eq!(ThemeTokens::for_mode(ThemeMode::Light).bg, LIGHT_TOKENS.bg);
    }

    #[test]
    fn parses_hex_into_egui_colour() {
        assert_eq!(
            parse_hex_color("#6B91FF"),
            Ok(Color32::from_rgb(0x6B, 0x91, 0xFF))
        );
        assert!(parse_hex_color("nope").is_err());
    }

    #[test]
    fn accent_foreground_is_readable_for_light_and_dark_accents() {
        let light_accent = RgbColor::new(255, 255, 255);
        let dark_accent = RgbColor::new(0, 0, 0);
        assert_eq!(
            readable_on_accent(light_accent),
            Color32::from_rgb(0x10, 0x12, 0x16)
        );
        assert_eq!(
            readable_on_accent(dark_accent),
            Color32::from_rgb(0xF3, 0xF4, 0xF6)
        );
    }

    #[test]
    fn builds_a_style_with_expected_foundations() {
        let style = build_theme(ThemeMode::Dark, RgbColor::default_accent());
        assert_eq!(style.visuals.panel_fill, DARK_TOKENS.bg);
        assert_eq!(
            style.visuals.selection.bg_fill,
            Color32::from_rgb(0x6B, 0x91, 0xFF)
        );
        assert_eq!(style.visuals.window_corner_radius, CornerRadius::ZERO);
        assert!(style.text_styles.contains_key(&egui::TextStyle::Heading));
    }
}

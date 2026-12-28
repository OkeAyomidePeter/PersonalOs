use crate::errors::{DataFormatError, ValidationError};

pub const DEFAULT_ACCENT_HEX: &str = "#6B91FF";

/// A validated sRGB colour. Domain code stores the components, not egui types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn default_accent() -> Self {
        Self::new(0x6B, 0x91, 0xFF)
    }

    /// Parse `#RRGGBB` or `RRGGBB` (case-insensitive) into a colour.
    pub fn parse_hex(value: &str) -> Result<Self, ValidationError> {
        let trimmed = value.trim();
        let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ValidationError::InvalidFormat {
                field: "accent colour",
                reason: "expected six hexadecimal digits in the form #RRGGBB".to_owned(),
            });
        }
        let r = parse_channel(&digits[0..2])?;
        let g = parse_channel(&digits[2..4])?;
        let b = parse_channel(&digits[4..6])?;
        Ok(Self::new(r, g, b))
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// WCAG relative luminance of the colour.
    pub fn relative_luminance(self) -> f64 {
        fn channel(value: u8) -> f64 {
            let value = f64::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// Choose a readable foreground for text placed on this colour.
    pub fn readable_foreground(self) -> Self {
        const NEAR_WHITE: RgbColor = RgbColor::new(0xF3, 0xF4, 0xF6);
        const NEAR_BLACK: RgbColor = RgbColor::new(0x10, 0x12, 0x16);
        if contrast_ratio(self, NEAR_WHITE) >= contrast_ratio(self, NEAR_BLACK) {
            NEAR_WHITE
        } else {
            NEAR_BLACK
        }
    }
}

fn parse_channel(pair: &str) -> Result<u8, ValidationError> {
    u8::from_str_radix(pair, 16).map_err(|_| ValidationError::InvalidFormat {
        field: "accent colour",
        reason: "expected six hexadecimal digits in the form #RRGGBB".to_owned(),
    })
}

pub fn contrast_ratio(a: RgbColor, b: RgbColor) -> f64 {
    let luminance_a = a.relative_luminance();
    let luminance_b = b.relative_luminance();
    let (lighter, darker) = if luminance_a >= luminance_b {
        (luminance_a, luminance_b)
    } else {
        (luminance_b, luminance_a)
    };
    (lighter + 0.05) / (darker + 0.05)
}

/// Persisted theme modes. Display labels are separate from storage values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

impl ThemeMode {
    pub const fn as_db_value(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_db_value(value: &str) -> Result<Self, DataFormatError> {
        match value {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(DataFormatError::UnknownEnum {
                kind: "theme mode",
                value: value.to_owned(),
            }),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Application configuration stored in the singleton settings row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettings {
    pub theme_mode: ThemeMode,
    pub accent: RgbColor,
    pub xp_enabled: bool,
    pub onboarding_completed: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

/// Settings created once for a fresh installation. This is configuration,
/// not user-domain content.
pub fn default_settings(now_ms: i64) -> AppSettings {
    AppSettings {
        theme_mode: ThemeMode::Dark,
        accent: RgbColor::default_accent(),
        xp_enabled: true,
        onboarding_completed: false,
        created_at_ms: now_ms,
        updated_at_ms: now_ms,
    }
}

/// Validate a user-entered accent colour and return its canonical form.
pub fn validate_accent_hex(input: &str) -> Result<String, ValidationError> {
    Ok(RgbColor::parse_hex(input)?.to_hex())
}

pub fn parse_accent_color(input: &str) -> Result<RgbColor, ValidationError> {
    RgbColor::parse_hex(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_and_unprefixed_hex() {
        assert_eq!(
            RgbColor::parse_hex("#6B91FF"),
            Ok(RgbColor::new(0x6B, 0x91, 0xFF))
        );
        assert_eq!(
            RgbColor::parse_hex("6b91ff"),
            Ok(RgbColor::new(0x6B, 0x91, 0xFF))
        );
        assert_eq!(
            RgbColor::parse_hex("  #ffffff  "),
            Ok(RgbColor::new(255, 255, 255))
        );
    }

    #[test]
    fn rejects_short_alpha_and_malformed_hex() {
        for value in ["", "#FFF", "#FFFFFFFF", "GGGGGG", "#12 34 56", "#12345"] {
            assert!(
                RgbColor::parse_hex(value).is_err(),
                "expected rejection for {value:?}"
            );
        }
    }

    #[test]
    fn canonicalises_to_uppercase_hash_form() {
        assert_eq!(validate_accent_hex("6b91ff").as_deref(), Ok("#6B91FF"));
        assert_eq!(RgbColor::new(0, 15, 255).to_hex(), "#000FFF");
    }

    #[test]
    fn chooses_readable_foreground_for_extremes() {
        assert_eq!(
            RgbColor::new(255, 255, 255).readable_foreground(),
            RgbColor::new(0x10, 0x12, 0x16)
        );
        assert_eq!(
            RgbColor::new(0, 0, 0).readable_foreground(),
            RgbColor::new(0xF3, 0xF4, 0xF6)
        );
        // #6B91FF is mid-luminance: near-black text has the higher WCAG ratio.
        assert_eq!(
            RgbColor::default_accent().readable_foreground(),
            RgbColor::new(0x10, 0x12, 0x16)
        );
    }

    #[test]
    fn readable_foreground_maximises_contrast() {
        for sample in [
            RgbColor::new(0x6B, 0x91, 0xFF),
            RgbColor::new(0xFF, 0xFF, 0xFF),
            RgbColor::new(0, 0, 0),
            RgbColor::new(0x80, 0x80, 0x80),
            RgbColor::new(0x10, 0x80, 0x20),
        ] {
            let chosen = sample.readable_foreground();
            let other = if chosen == RgbColor::new(0x10, 0x12, 0x16) {
                RgbColor::new(0xF3, 0xF4, 0xF6)
            } else {
                RgbColor::new(0x10, 0x12, 0x16)
            };
            assert!(
                contrast_ratio(sample, chosen) >= contrast_ratio(sample, other),
                "chosen foreground must have the greater contrast for {sample:?}"
            );
        }
    }

    #[test]
    fn contrast_ratio_is_symmetric_and_at_least_one() {
        let a = RgbColor::new(0x10, 0x12, 0x16);
        let b = RgbColor::new(0xF3, 0xF4, 0xF6);
        assert!((contrast_ratio(a, b) - contrast_ratio(b, a)).abs() < f64::EPSILON);
        assert!(contrast_ratio(a, b) >= 1.0);
    }

    #[test]
    fn theme_mode_round_trips_and_rejects_unknown_values() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            assert_eq!(ThemeMode::from_db_value(mode.as_db_value()), Ok(mode));
        }
        assert_eq!(
            ThemeMode::from_db_value("solarized"),
            Err(DataFormatError::UnknownEnum {
                kind: "theme mode",
                value: "solarized".to_owned()
            })
        );
        assert!(ThemeMode::from_db_value("").is_err());
    }

    #[test]
    fn defaults_match_the_specification() {
        let settings = default_settings(1_000);
        assert_eq!(settings.theme_mode, ThemeMode::Dark);
        assert_eq!(settings.accent.to_hex(), DEFAULT_ACCENT_HEX);
        assert!(settings.xp_enabled);
        assert_eq!(settings.created_at_ms, 1_000);
        assert_eq!(settings.updated_at_ms, 1_000);
    }
}

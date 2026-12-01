//! What the user chose in the operating system.

use vitral_core::Color;

/// Light or dark, as the user prefers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

/// The appearance preferences of the operating system. The platform layer reads them and
/// keeps them up to date; themes follow them.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemPreferences {
    pub color_scheme: ColorScheme,
    /// The accent color the user picked, if the system has one.
    pub accent: Option<Color>,
    /// The family of the system's interface font, if known.
    pub font_family: Option<String>,
    /// How much larger than normal the user wants text, such as 1.25. Always positive.
    pub text_scale: f32,
    pub high_contrast: bool,
    /// Whether the user asked for less motion: animations should be instant or very short.
    pub reduce_motion: bool,
    /// Whether the user asked for less transparency: surfaces should be opaque.
    pub reduce_transparency: bool,
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            color_scheme: ColorScheme::Light,
            accent: None,
            font_family: None,
            text_scale: 1.0,
            high_contrast: false,
            reduce_motion: false,
            reduce_transparency: false,
        }
    }
}

impl SystemPreferences {
    /// The preferences with values that cannot be used replaced: a text scale that is not a
    /// positive number becomes 1, and an empty font family is dropped. Text scales are kept
    /// between 0.5 and 4.
    pub fn sanitized(mut self) -> Self {
        self.text_scale = if self.text_scale.is_finite() && self.text_scale > 0.0 {
            self.text_scale.clamp(0.5, 4.0)
        } else {
            1.0
        };
        if self
            .font_family
            .as_deref()
            .is_some_and(|family| family.trim().is_empty())
        {
            self.font_family = None;
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_values_are_replaced() {
        let preferences = SystemPreferences {
            text_scale: f32::NAN,
            font_family: Some("  ".into()),
            ..SystemPreferences::default()
        }
        .sanitized();
        assert_eq!(preferences.text_scale, 1.0);
        assert_eq!(preferences.font_family, None);
        let huge = SystemPreferences {
            text_scale: 40.0,
            ..SystemPreferences::default()
        };
        assert_eq!(huge.sanitized().text_scale, 4.0);
    }
}

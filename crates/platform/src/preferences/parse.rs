//! Turning the values each system stores into [`SystemPreferences`]. Kept apart from the
//! system calls so it is tested on every platform.

use vitral_core::Color;
use vitral_theme::{ColorScheme, SystemPreferences};

/// A value read from the XDG desktop portal's settings.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PortalValue {
    U32(u32),
    I32(i32),
    F64(f64),
    Text(String),
    /// Red, green and blue, from 0 to 1.
    Rgb(f64, f64, f64),
}

impl PortalValue {
    fn as_u32(&self) -> Option<u32> {
        match *self {
            PortalValue::U32(value) => Some(value),
            PortalValue::I32(value) => u32::try_from(value).ok(),
            _ => None,
        }
    }

    fn as_f64(&self) -> Option<f64> {
        match *self {
            PortalValue::F64(value) => Some(value),
            PortalValue::U32(value) => Some(f64::from(value)),
            PortalValue::I32(value) => Some(f64::from(value)),
            PortalValue::Text(ref text) => text.trim().parse().ok(),
            PortalValue::Rgb(..) => None,
        }
    }
}

/// Applies one portal setting. Settings Vitral does not use are ignored.
pub(crate) fn apply_portal(
    preferences: &mut SystemPreferences,
    namespace: &str,
    key: &str,
    value: &PortalValue,
) {
    match (namespace, key) {
        ("org.freedesktop.appearance", "color-scheme") => {
            // 0 means no preference, 1 dark, 2 light.
            preferences.color_scheme = match value.as_u32() {
                Some(1) => ColorScheme::Dark,
                _ => ColorScheme::Light,
            };
        }
        ("org.freedesktop.appearance", "accent-color") => {
            preferences.accent = match *value {
                PortalValue::Rgb(red, green, blue) => unit_color(red, green, blue),
                _ => None,
            };
        }
        ("org.freedesktop.appearance", "contrast") => {
            preferences.high_contrast = value.as_u32() == Some(1);
        }
        ("org.freedesktop.appearance", "reduced-motion") => {
            preferences.reduce_motion = value.as_u32() == Some(1);
        }
        ("org.gnome.desktop.interface", "font-name") => {
            if let PortalValue::Text(name) = value
                && let Some(family) = pango_family(name)
            {
                preferences.font_family = Some(family);
            }
        }
        ("org.gnome.desktop.interface", "text-scaling-factor") => {
            if let Some(scale) = value
                .as_f64()
                .filter(|scale| scale.is_finite() && *scale > 0.0)
            {
                preferences.text_scale = scale as f32;
            }
        }
        ("org.gnome.desktop.interface", "enable-animations") => {
            if let Some(enabled) = value.as_u32() {
                preferences.reduce_motion = enabled == 0;
            }
        }
        ("org.kde.kdeglobals.General", "font") => {
            if let PortalValue::Text(description) = value
                && let Some(family) = qt_family(description)
            {
                preferences.font_family = Some(family);
            }
        }
        ("org.kde.kdeglobals.KDE", "AnimationDurationFactor") => {
            if let Some(factor) = value.as_f64() {
                preferences.reduce_motion = factor <= 0.0;
            }
        }
        _ => {}
    }
}

/// A color from components between 0 and 1. The portal reports components out of that range
/// when the user picked no accent.
pub(crate) fn unit_color(red: f64, green: f64, blue: f64) -> Option<Color> {
    let valid = |value: f64| (0.0..=1.0).contains(&value);
    (valid(red) && valid(green) && valid(blue))
        .then(|| Color::rgba(red as f32, green as f32, blue as f32, 1.0))
}

/// The family of a Pango font description such as `"Cantarell Bold 11"`.
pub(crate) fn pango_family(description: &str) -> Option<String> {
    const STYLE_WORDS: [&str; 22] = [
        "thin",
        "ultra-light",
        "extra-light",
        "light",
        "semi-light",
        "book",
        "regular",
        "normal",
        "medium",
        "semi-bold",
        "demi-bold",
        "bold",
        "ultra-bold",
        "extra-bold",
        "heavy",
        "black",
        "italic",
        "oblique",
        "condensed",
        "expanded",
        "small-caps",
        "roman",
    ];
    let description = description.split(',').next()?.trim();
    let mut words: Vec<&str> = description.split_whitespace().collect();
    if words
        .last()
        .is_some_and(|last| last.trim_end_matches("px").parse::<f32>().is_ok())
    {
        words.pop();
    }
    while words.len() > 1
        && words
            .last()
            .is_some_and(|last| STYLE_WORDS.contains(&last.to_ascii_lowercase().as_str()))
    {
        words.pop();
    }
    let family = words.join(" ");
    (!family.is_empty()).then_some(family)
}

/// The family of a Qt font description such as `"Noto Sans,10,-1,5,50,0,0,0,0,0"`.
pub(crate) fn qt_family(description: &str) -> Option<String> {
    let family = description.split(',').next()?.trim();
    (!family.is_empty()).then(|| family.to_owned())
}

/// A Windows color with 8-bit channels.
pub(crate) fn windows_color(alpha: u8, red: u8, green: u8, blue: u8) -> Color {
    Color::from_rgba8(red, green, blue, alpha)
}

/// The text of a fixed-size UTF-16 name, such as a `LOGFONTW` face name.
pub(crate) fn utf16_name(name: &[u16]) -> Option<String> {
    let end = name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.len());
    let text = String::from_utf16_lossy(&name[..end]);
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Whether a system background color is dark, which tells a dark mode apart.
pub(crate) fn is_dark_background(color: Color) -> bool {
    vitral_theme::luminance(color) < 0.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_settings_fill_the_preferences() {
        let mut preferences = SystemPreferences::default();
        let appearance = "org.freedesktop.appearance";
        apply_portal(
            &mut preferences,
            appearance,
            "color-scheme",
            &PortalValue::U32(1),
        );
        apply_portal(
            &mut preferences,
            appearance,
            "accent-color",
            &PortalValue::Rgb(0.2, 0.4, 1.0),
        );
        apply_portal(
            &mut preferences,
            appearance,
            "contrast",
            &PortalValue::U32(1),
        );
        apply_portal(
            &mut preferences,
            appearance,
            "reduced-motion",
            &PortalValue::U32(1),
        );
        let gnome = "org.gnome.desktop.interface";
        apply_portal(
            &mut preferences,
            gnome,
            "font-name",
            &PortalValue::Text("Cantarell Bold 11".into()),
        );
        apply_portal(
            &mut preferences,
            gnome,
            "text-scaling-factor",
            &PortalValue::F64(1.25),
        );
        apply_portal(
            &mut preferences,
            "org.unknown",
            "anything",
            &PortalValue::U32(9),
        );
        assert_eq!(preferences.color_scheme, ColorScheme::Dark);
        assert_eq!(preferences.accent, Some(Color::rgba(0.2, 0.4, 1.0, 1.0)));
        assert!(preferences.high_contrast && preferences.reduce_motion);
        assert_eq!(preferences.font_family.as_deref(), Some("Cantarell"));
        assert_eq!(preferences.text_scale, 1.25);
    }

    #[test]
    fn unset_and_odd_portal_values() {
        let mut preferences = SystemPreferences {
            color_scheme: ColorScheme::Dark,
            ..SystemPreferences::default()
        };
        let appearance = "org.freedesktop.appearance";
        // "No preference" is light.
        apply_portal(
            &mut preferences,
            appearance,
            "color-scheme",
            &PortalValue::U32(0),
        );
        assert_eq!(preferences.color_scheme, ColorScheme::Light);
        // Components out of range mean no accent was picked.
        apply_portal(
            &mut preferences,
            appearance,
            "accent-color",
            &PortalValue::Rgb(-1.0, 0.5, 0.5),
        );
        assert_eq!(preferences.accent, None);
        apply_portal(
            &mut preferences,
            "org.gnome.desktop.interface",
            "text-scaling-factor",
            &PortalValue::F64(-3.0),
        );
        assert_eq!(preferences.text_scale, 1.0);
        apply_portal(
            &mut preferences,
            "org.kde.kdeglobals.KDE",
            "AnimationDurationFactor",
            &PortalValue::Text("0".into()),
        );
        assert!(preferences.reduce_motion);
        apply_portal(
            &mut preferences,
            "org.kde.kdeglobals.General",
            "font",
            &PortalValue::Text("Noto Sans,10,-1,5,50,0,0,0,0,0".into()),
        );
        assert_eq!(preferences.font_family.as_deref(), Some("Noto Sans"));
    }

    #[test]
    fn font_descriptions() {
        assert_eq!(pango_family("Cantarell 11").as_deref(), Some("Cantarell"));
        assert_eq!(
            pango_family("Noto Sans Semi-Bold Italic 10").as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(pango_family("Ubuntu").as_deref(), Some("Ubuntu"));
        assert_eq!(
            pango_family("Inter, Cantarell 12px").as_deref(),
            Some("Inter")
        );
        // A family made only of a style word is still a family.
        assert_eq!(pango_family("Black 12").as_deref(), Some("Black"));
        assert_eq!(pango_family("  "), None);
        assert_eq!(qt_family(",10"), None);
    }

    #[test]
    fn windows_values() {
        assert_eq!(
            windows_color(255, 0, 120, 212),
            Color::from_rgba8(0, 120, 212, 255)
        );
        let mut name = [0u16; 32];
        for (slot, unit) in name.iter_mut().zip("Segoe UI".encode_utf16()) {
            *slot = unit;
        }
        assert_eq!(utf16_name(&name).as_deref(), Some("Segoe UI"));
        assert_eq!(utf16_name(&[0; 4]), None);
        assert!(is_dark_background(Color::from_rgba8(32, 32, 32, 255)));
        assert!(!is_dark_background(Color::WHITE));
    }
}

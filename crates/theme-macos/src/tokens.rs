//! macOS HIG tokens: neutral surfaces, compact typography, subtle shadows and vibrancy-like
//! translucent floating layers.

use std::time::Duration;
use vitral_core::{Color, Point, Shadow};
use vitral_text::{FontFamily, TextStyle};
use vitral_theme::{
    ColorRoles, Easing, Elevation, Material, Materials, Mode, Motion, Radii, Shape, Spacing,
    SystemPreferences, Theme, Typography, Variant, composite, contrast_ratio,
};
use vitral_view::ThemeChoice;

fn hex(value: &str) -> Color {
    Color::from_hex(value).unwrap_or(Color::BLACK)
}

fn palette(colors: [&str; 8]) -> [Color; 8] {
    colors.map(hex)
}

/// Builds the macOS HIG theme for `mode`.
pub fn theme(mode: Mode) -> Theme {
    let mut colors = colors(mode);
    colors.selection = safe_selection(colors.selection, &colors, mode);
    Theme {
        variant: Variant::Balanced,
        mode,
        materials: materials(mode, &colors),
        shape: shape(mode),
        spacing: Spacing {
            steps: [2.0, 4.0, 8.0, 12.0, 16.0, 20.0, 28.0, 40.0],
        },
        typography: typography(),
        elevation: elevation(mode),
        motion: Motion {
            fast: Duration::from_millis(120),
            normal: Duration::from_millis(220),
            slow: Duration::from_millis(320),
            caret_blink: Duration::from_millis(520),
            standard: Easing::new(0.25, 0.1, 0.25, 1.0),
            enter: Easing::new(0.16, 1.0, 0.3, 1.0),
            exit: Easing::new(0.4, 0.0, 1.0, 1.0),
        },
        colors,
    }
}

/// Builds the macOS HIG theme following `preferences`.
pub fn from_preferences(preferences: &SystemPreferences) -> Theme {
    let preferences = preferences.clone().sanitized();
    theme(Mode::from_preferences(&preferences)).with_preferences(&preferences)
}

/// A reactive [`ThemeChoice`] that tracks system preferences using the macOS theme.
pub fn theme_choice() -> ThemeChoice {
    ThemeChoice::follow_with("vitral-theme-macos", from_preferences)
}

fn safe_selection(color: Color, colors: &ColorRoles, mode: Mode) -> Color {
    let minimum = if mode.is_high_contrast() { 7.0 } else { 4.5 };
    let mut alpha = color.a;
    while alpha > 0.1 {
        let shown = composite(color.with_alpha(alpha), colors.surface);
        if contrast_ratio(colors.text, shown) >= minimum {
            break;
        }
        alpha -= 0.05;
    }
    color.with_alpha(alpha.max(0.1))
}

fn colors(mode: Mode) -> ColorRoles {
    match mode {
        Mode::Light => {
            let accent = hex("#0066cc");
            ColorRoles {
                surface: hex("#f5f5f7"),
                raised_surface: Color::WHITE,
                text: hex("#1d1d1f"),
                muted_text: hex("#57575c"),
                accent,
                accent_text: Color::WHITE,
                border: hex("#d2d2d7"),
                control_border: hex("#76767b"),
                focus_ring: accent,
                danger: hex("#c92a2a"),
                danger_text: Color::WHITE,
                warning: hex("#945200"),
                success: hex("#1b7a38"),
                selection: accent.with_alpha(0.28),
                scrollbar: hex("#1d1d1f").with_alpha(0.32),
                disabled_text: hex("#727278"),
                disabled_surface: hex("#ebebee"),
                disabled_border: hex("#d2d2d7"),
                data: palette([
                    "#0066cc", "#b34600", "#0c7c72", "#783ec9", "#bf2a68", "#5e6e0a", "#855224",
                    "#4a6382",
                ]),
            }
        }
        Mode::Dark => {
            let accent = hex("#4da3ff");
            ColorRoles {
                surface: hex("#1e1e1e"),
                raised_surface: hex("#2a2a2c"),
                text: hex("#f5f5f7"),
                muted_text: hex("#babac0"),
                accent,
                accent_text: Color::BLACK,
                border: hex("#3d3d40"),
                control_border: hex("#828287"),
                focus_ring: accent,
                danger: hex("#ff6961"),
                danger_text: Color::BLACK,
                warning: hex("#ffd426"),
                success: hex("#4cd964"),
                selection: accent.with_alpha(0.36),
                scrollbar: hex("#f5f5f7").with_alpha(0.32),
                disabled_text: hex("#85858a"),
                disabled_surface: hex("#262628"),
                disabled_border: hex("#3d3d40"),
                data: palette([
                    "#4da3ff", "#ff9f43", "#4cd964", "#bf8aff", "#ff6ea6", "#d2db4c", "#e0a268",
                    "#9cb4d4",
                ]),
            }
        }
        Mode::HighContrastLight => ColorRoles {
            surface: Color::WHITE,
            raised_surface: Color::WHITE,
            text: Color::BLACK,
            muted_text: hex("#242424"),
            accent: hex("#003fb3"),
            accent_text: Color::WHITE,
            border: Color::BLACK,
            control_border: Color::BLACK,
            focus_ring: hex("#003fb3"),
            danger: hex("#9e0000"),
            danger_text: Color::WHITE,
            warning: hex("#6b3d00"),
            success: hex("#004d14"),
            selection: hex("#003fb3").with_alpha(0.25),
            scrollbar: Color::BLACK.with_alpha(0.75),
            disabled_text: hex("#595959"),
            disabled_surface: hex("#ebebeb"),
            disabled_border: hex("#595959"),
            data: palette([
                "#003fb3", "#a33f00", "#00664d", "#5c1fb3", "#9e0055", "#4d5500", "#6b3d00",
                "#000000",
            ]),
        },
        Mode::HighContrastDark => ColorRoles {
            surface: Color::BLACK,
            raised_surface: Color::BLACK,
            text: Color::WHITE,
            muted_text: hex("#e2e2e2"),
            accent: hex("#ffd400"),
            accent_text: Color::BLACK,
            border: Color::WHITE,
            control_border: Color::WHITE,
            focus_ring: hex("#ffd400"),
            danger: hex("#ff8080"),
            danger_text: Color::BLACK,
            warning: hex("#ffd400"),
            success: hex("#7dff9b"),
            selection: hex("#ffd400").with_alpha(0.35),
            scrollbar: Color::WHITE.with_alpha(0.75),
            disabled_text: hex("#a6a6a6"),
            disabled_surface: hex("#1c1c1c"),
            disabled_border: hex("#a6a6a6"),
            data: palette([
                "#ffd400", "#66d9ff", "#7dff9b", "#ff9eff", "#ff8080", "#ffffff", "#ffb366",
                "#b3b3ff",
            ]),
        },
    }
}

fn shape(mode: Mode) -> Shape {
    let strong = mode.is_high_contrast();
    Shape {
        radii: Radii {
            small: 5.0,
            medium: 6.0,
            large: 12.0,
        },
        border_width: if strong { 2.0 } else { 1.0 },
        strong_border_width: 2.0,
        focus_ring_width: 3.0,
        focus_ring_offset: 1.0,
        scrollbar_width: 7.0,
    }
}

fn typography() -> Typography {
    let style = |size: f32, weight: u16, line_height: f32| TextStyle {
        size,
        weight,
        line_height,
        ..TextStyle::default()
    };
    Typography {
        display: style(28.0, 700, 1.18),
        title: style(20.0, 600, 1.25),
        heading: style(15.0, 600, 1.32),
        body: style(13.0, 400, 1.4),
        label: style(13.0, 500, 1.3),
        caption: style(11.0, 400, 1.32),
        code: TextStyle {
            family: FontFamily::Monospace,
            ..style(12.0, 400, 1.45)
        },
    }
}

fn elevation(mode: Mode) -> Elevation {
    let strength = match mode {
        Mode::HighContrastLight | Mode::HighContrastDark => 0.0,
        Mode::Dark => 0.55,
        Mode::Light => 0.16,
    };
    let shadow = |y: f32, blur: f32, alpha: f32| {
        (strength > 0.0).then(|| {
            Shadow::new(
                Point::new(0.0, y),
                blur,
                0.0,
                Color::BLACK.with_alpha(alpha * strength),
            )
        })
    };
    Elevation {
        levels: [
            None,
            shadow(1.0, 2.0, 0.8),
            shadow(3.0, 8.0, 0.9),
            shadow(10.0, 22.0, 1.0),
            shadow(18.0, 38.0, 1.2),
        ],
    }
}

fn materials(mode: Mode, colors: &ColorRoles) -> Materials {
    let opaque = Materials {
        base: Material::Opaque(colors.surface),
        raised: Material::Opaque(colors.raised_surface),
        floating: Material::Opaque(colors.raised_surface),
        overlay: Material::Opaque(colors.raised_surface),
    };
    if mode.is_high_contrast() {
        return opaque;
    }
    let alpha = if mode.is_dark() { 0.9 } else { 0.92 };
    Materials {
        raised: Material::Translucent {
            tint: colors.raised_surface.with_alpha(alpha),
            blur: 22.0,
        },
        floating: Material::Translucent {
            tint: colors.raised_surface.with_alpha(alpha),
            blur: 28.0,
        },
        overlay: Material::Translucent {
            tint: colors.raised_surface.with_alpha(alpha + 0.02),
            blur: 36.0,
        },
        ..opaque
    }
}

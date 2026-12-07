//! Windows 11 Fluent 2 tokens: Mica-inspired neutral surfaces, crisp control outlines and
//! acrylic floating layers.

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

/// Builds the Windows 11 Fluent 2 theme for `mode`.
pub fn theme(mode: Mode) -> Theme {
    let mut colors = colors(mode);
    colors.selection = safe_selection(colors.selection, &colors, mode);
    Theme {
        variant: Variant::Balanced,
        mode,
        materials: materials(mode, &colors),
        shape: shape(mode),
        spacing: Spacing {
            steps: [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0],
        },
        typography: typography(),
        elevation: elevation(mode),
        motion: Motion {
            fast: Duration::from_millis(83),
            normal: Duration::from_millis(167),
            slow: Duration::from_millis(250),
            caret_blink: Duration::from_millis(530),
            standard: Easing::new(0.1, 0.9, 0.2, 1.0),
            enter: Easing::new(0.0, 0.0, 0.0, 1.0),
            exit: Easing::new(0.7, 0.0, 1.0, 1.0),
        },
        colors,
    }
}

/// Builds the Windows 11 Fluent 2 theme following `preferences`.
pub fn from_preferences(preferences: &SystemPreferences) -> Theme {
    let preferences = preferences.clone().sanitized();
    theme(Mode::from_preferences(&preferences)).with_preferences(&preferences)
}

/// A reactive [`ThemeChoice`] that tracks system preferences using the Fluent 2 theme.
pub fn theme_choice() -> ThemeChoice {
    ThemeChoice::follow_with("vitral-theme-fluent", from_preferences)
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
            let accent = hex("#005fb8");
            ColorRoles {
                surface: hex("#f3f3f3"),
                raised_surface: hex("#fbfbfb"),
                text: hex("#1b1b1b"),
                muted_text: hex("#55585e"),
                accent,
                accent_text: Color::WHITE,
                border: hex("#dedede"),
                control_border: hex("#6e7075"),
                focus_ring: hex("#1b1b1b"),
                danger: hex("#c42b1c"),
                danger_text: Color::WHITE,
                warning: hex("#8f5300"),
                success: hex("#0f7b0f"),
                selection: accent.with_alpha(0.28),
                scrollbar: hex("#1b1b1b").with_alpha(0.38),
                disabled_text: hex("#6c6f75"),
                disabled_surface: hex("#eaeaea"),
                disabled_border: hex("#d4d4d4"),
                data: palette([
                    "#005fb8", "#b34806", "#0f7b0f", "#7a3fb8", "#b82d63", "#5d6e0f", "#8a5321",
                    "#3b6387",
                ]),
            }
        }
        Mode::Dark => {
            let accent = hex("#60cdff");
            ColorRoles {
                surface: hex("#202020"),
                raised_surface: hex("#2c2c2c"),
                text: hex("#ffffff"),
                muted_text: hex("#c2c2c2"),
                accent,
                accent_text: hex("#000000"),
                border: hex("#3d3d3d"),
                control_border: hex("#8a8a8a"),
                focus_ring: Color::WHITE,
                danger: hex("#ff99a4"),
                danger_text: hex("#000000"),
                warning: hex("#fce100"),
                success: hex("#6ccb5f"),
                selection: accent.with_alpha(0.36),
                scrollbar: hex("#ffffff").with_alpha(0.38),
                disabled_text: hex("#878787"),
                disabled_surface: hex("#282828"),
                disabled_border: hex("#3d3d3d"),
                data: palette([
                    "#60cdff", "#ffa057", "#6ccb5f", "#c996ff", "#ff82b2", "#d8e05a", "#e6ab73",
                    "#9ec5eb",
                ]),
            }
        }
        Mode::HighContrastLight => ColorRoles {
            surface: Color::WHITE,
            raised_surface: Color::WHITE,
            text: Color::BLACK,
            muted_text: hex("#262626"),
            accent: hex("#0037b3"),
            accent_text: Color::WHITE,
            border: Color::BLACK,
            control_border: Color::BLACK,
            focus_ring: hex("#0037b3"),
            danger: hex("#9e0000"),
            danger_text: Color::WHITE,
            warning: hex("#6b3d00"),
            success: hex("#004d14"),
            selection: hex("#0037b3").with_alpha(0.25),
            scrollbar: Color::BLACK.with_alpha(0.75),
            disabled_text: hex("#595959"),
            disabled_surface: hex("#ebebeb"),
            disabled_border: hex("#595959"),
            data: palette([
                "#0037b3", "#a33f00", "#00664d", "#5c1fb3", "#9e0055", "#4d5500", "#6b3d00",
                "#000000",
            ]),
        },
        Mode::HighContrastDark => ColorRoles {
            surface: Color::BLACK,
            raised_surface: Color::BLACK,
            text: Color::WHITE,
            muted_text: hex("#e0e0e0"),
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
            small: 4.0,
            medium: 4.0,
            large: 8.0,
        },
        border_width: if strong { 2.0 } else { 1.0 },
        strong_border_width: 2.0,
        focus_ring_width: if strong { 3.0 } else { 2.0 },
        focus_ring_offset: 2.0,
        scrollbar_width: 6.0,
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
        display: style(32.0, 600, 1.18),
        title: style(20.0, 600, 1.3),
        heading: style(16.0, 600, 1.35),
        body: style(14.0, 400, 1.43),
        label: style(14.0, 500, 1.35),
        caption: style(12.0, 400, 1.33),
        code: TextStyle {
            family: FontFamily::Monospace,
            ..style(13.0, 400, 1.45)
        },
    }
}

fn elevation(mode: Mode) -> Elevation {
    let strength = match mode {
        Mode::HighContrastLight | Mode::HighContrastDark => 0.0,
        Mode::Dark => 0.45,
        Mode::Light => 0.14,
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
            shadow(1.0, 2.0, 0.9),
            shadow(2.0, 6.0, 1.0),
            shadow(8.0, 16.0, 1.1),
            shadow(16.0, 32.0, 1.3),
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
        floating: Material::Translucent {
            tint: colors.raised_surface.with_alpha(alpha),
            blur: 30.0,
        },
        overlay: Material::Translucent {
            tint: colors.raised_surface.with_alpha(alpha + 0.02),
            blur: 40.0,
        },
        ..opaque
    }
}

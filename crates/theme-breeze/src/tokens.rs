//! KDE Plasma Breeze tokens: crisp 1px hairlines, compact corner radii and high-clarity
//! light and dark surfaces.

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

/// Builds the KDE Plasma Breeze theme for `mode`.
pub fn theme(mode: Mode) -> Theme {
    let mut colors = colors(mode);
    colors.selection = safe_selection(colors.selection, &colors, mode);
    Theme {
        variant: Variant::Neutral,
        mode,
        materials: materials(&colors),
        shape: shape(mode),
        spacing: Spacing {
            steps: [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0],
        },
        typography: typography(),
        elevation: elevation(mode),
        motion: Motion {
            fast: Duration::from_millis(100),
            normal: Duration::from_millis(180),
            slow: Duration::from_millis(280),
            caret_blink: Duration::from_millis(530),
            standard: Easing::new(0.2, 0.0, 0.0, 1.0),
            enter: Easing::new(0.0, 0.0, 0.2, 1.0),
            exit: Easing::new(0.4, 0.0, 1.0, 1.0),
        },
        colors,
    }
}

/// Builds the KDE Plasma Breeze theme following `preferences`.
pub fn from_preferences(preferences: &SystemPreferences) -> Theme {
    let preferences = preferences.clone().sanitized();
    theme(Mode::from_preferences(&preferences)).with_preferences(&preferences)
}

/// A reactive [`ThemeChoice`] that tracks system preferences using the KDE Breeze theme.
pub fn theme_choice() -> ThemeChoice {
    ThemeChoice::follow_with("vitral-theme-breeze", from_preferences)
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
            let accent = hex("#1d70b8");
            ColorRoles {
                surface: hex("#eff0f1"),
                raised_surface: hex("#fcfcfc"),
                text: hex("#232629"),
                muted_text: hex("#555c63"),
                accent,
                accent_text: Color::WHITE,
                border: hex("#bdc3c7"),
                control_border: hex("#6c737a"),
                focus_ring: accent,
                danger: hex("#c02835"),
                danger_text: Color::WHITE,
                warning: hex("#9a5200"),
                success: hex("#1e7d45"),
                selection: accent.with_alpha(0.26),
                scrollbar: hex("#232629").with_alpha(0.35),
                disabled_text: hex("#6e757c"),
                disabled_surface: hex("#e3e5e7"),
                disabled_border: hex("#bdc3c7"),
                data: palette([
                    "#1d70b8", "#ae4500", "#1e7d45", "#7a3db8", "#b82d63", "#5e6e10", "#8a5624",
                    "#4a6582",
                ]),
            }
        }
        Mode::Dark => {
            let accent = hex("#3daee9");
            ColorRoles {
                surface: hex("#1b1e20"),
                raised_surface: hex("#232629"),
                text: hex("#fcfcfc"),
                muted_text: hex("#a8b0b8"),
                accent,
                accent_text: hex("#0b1922"),
                border: hex("#454b52"),
                control_border: hex("#828a92"),
                focus_ring: accent,
                danger: hex("#f36775"),
                danger_text: hex("#140406"),
                warning: hex("#f6b93b"),
                success: hex("#4cd17b"),
                selection: accent.with_alpha(0.34),
                scrollbar: hex("#fcfcfc").with_alpha(0.35),
                disabled_text: hex("#7c838a"),
                disabled_surface: hex("#282c30"),
                disabled_border: hex("#454b52"),
                data: palette([
                    "#3daee9", "#ffa048", "#4cd17b", "#c38cff", "#ff70a2", "#d0db4d", "#dfa26b",
                    "#9cb6d4",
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
            small: 3.0,
            medium: 4.0,
            large: 6.0,
        },
        border_width: if strong { 2.0 } else { 1.0 },
        strong_border_width: 2.0,
        focus_ring_width: if strong { 3.0 } else { 2.0 },
        focus_ring_offset: 2.0,
        scrollbar_width: 8.0,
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
        display: style(30.0, 700, 1.15),
        title: style(20.0, 600, 1.25),
        heading: style(16.0, 600, 1.3),
        body: style(13.5, 400, 1.45),
        label: style(13.5, 500, 1.3),
        caption: style(11.5, 400, 1.35),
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
            shadow(1.0, 2.0, 0.8),
            shadow(2.0, 6.0, 0.9),
            shadow(6.0, 14.0, 1.0),
            shadow(12.0, 28.0, 1.15),
        ],
    }
}

fn materials(colors: &ColorRoles) -> Materials {
    Materials {
        base: Material::Opaque(colors.surface),
        raised: Material::Opaque(colors.raised_surface),
        floating: Material::Opaque(colors.raised_surface),
        overlay: Material::Opaque(colors.raised_surface),
    }
}

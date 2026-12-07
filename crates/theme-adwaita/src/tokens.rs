//! GNOME Adwaita tokens: clean opaque surfaces, generous corner radii and crisp semantic
//! accents.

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

/// Builds the GNOME Adwaita theme for `mode`.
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
            fast: Duration::from_millis(120),
            normal: Duration::from_millis(200),
            slow: Duration::from_millis(320),
            caret_blink: Duration::from_millis(530),
            standard: Easing::new(0.2, 0.0, 0.0, 1.0),
            enter: Easing::new(0.0, 0.0, 0.2, 1.0),
            exit: Easing::new(0.4, 0.0, 1.0, 1.0),
        },
        colors,
    }
}

/// Builds the GNOME Adwaita theme following `preferences`.
pub fn from_preferences(preferences: &SystemPreferences) -> Theme {
    let preferences = preferences.clone().sanitized();
    theme(Mode::from_preferences(&preferences)).with_preferences(&preferences)
}

/// A reactive [`ThemeChoice`] that tracks system preferences using the GNOME Adwaita theme.
pub fn theme_choice() -> ThemeChoice {
    ThemeChoice::follow_with("vitral-theme-adwaita", from_preferences)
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
            let accent = hex("#1c71d8");
            ColorRoles {
                surface: hex("#fafafa"),
                raised_surface: Color::WHITE,
                text: hex("#2e2e32"),
                muted_text: hex("#5b5b63"),
                accent,
                accent_text: Color::WHITE,
                border: hex("#dadadd"),
                control_border: hex("#6e6e77"),
                focus_ring: accent,
                danger: hex("#c01c28"),
                danger_text: Color::WHITE,
                warning: hex("#9c5500"),
                success: hex("#1f7a4c"),
                selection: accent.with_alpha(0.26),
                scrollbar: hex("#2e2e32").with_alpha(0.32),
                disabled_text: hex("#72727a"),
                disabled_surface: hex("#ededf0"),
                disabled_border: hex("#dadadd"),
                data: palette([
                    "#1c71d8", "#c64600", "#1f7a4c", "#813d9c", "#bf2a6a", "#636d0e", "#865e3c",
                    "#4d6884",
                ]),
            }
        }
        Mode::Dark => {
            let accent = hex("#78aeed");
            ColorRoles {
                surface: hex("#242424"),
                raised_surface: hex("#303030"),
                text: Color::WHITE,
                muted_text: hex("#b8b8be"),
                accent,
                accent_text: hex("#0b1626"),
                border: hex("#444448"),
                control_border: hex("#87878f"),
                focus_ring: accent,
                danger: hex("#ff7b63"),
                danger_text: hex("#1f0603"),
                warning: hex("#f8e45c"),
                success: hex("#57e389"),
                selection: accent.with_alpha(0.34),
                scrollbar: Color::WHITE.with_alpha(0.34),
                disabled_text: hex("#85858c"),
                disabled_surface: hex("#2c2c2c"),
                disabled_border: hex("#444448"),
                data: palette([
                    "#78aeed", "#ffa348", "#57e389", "#dc8add", "#ff7b9d", "#e5e059", "#cdab8f",
                    "#9eb6d4",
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
            small: 6.0,
            medium: 6.0,
            large: 12.0,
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
        display: style(30.0, 800, 1.15),
        title: style(22.0, 700, 1.25),
        heading: style(16.0, 700, 1.3),
        body: style(14.0, 400, 1.45),
        label: style(14.0, 600, 1.3),
        caption: style(12.0, 400, 1.35),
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
            shadow(1.0, 3.0, 0.85),
            shadow(3.0, 8.0, 0.95),
            shadow(6.0, 18.0, 1.05),
            shadow(12.0, 32.0, 1.2),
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

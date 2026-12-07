//! A complete theme, and Vitral's own theme in its variants and modes.

use crate::{
    contrast::{composite, contrast_ratio, readable_on, with_contrast},
    preferences::{ColorScheme, SystemPreferences},
    tokens::{
        ColorRoles, Easing, Elevation, Material, Materials, Motion, Radii, Shape, Spacing,
        Typography,
    },
};
use std::time::Duration;
use vitral_core::{Color, Point, Shadow};
use vitral_text::{FontFamily, TextStyle};

/// The character of Vitral's own theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Variant {
    /// Clean and quiet, with opaque surfaces everywhere.
    Neutral,
    /// A neutral base with translucency only on layers that float above the content.
    #[default]
    Balanced,
    /// Translucent surfaces with blur, layering and depth. Secondary text is stronger
    /// than in the others, so it reads over what shows through.
    Glass,
}

/// Light, dark or high contrast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Light,
    Dark,
    /// Maximum legibility: black text on white.
    HighContrastLight,
    /// Maximum legibility: white text on black.
    HighContrastDark,
}

impl Mode {
    /// The mode that matches the user's system preferences.
    pub fn from_preferences(preferences: &SystemPreferences) -> Self {
        match (preferences.high_contrast, preferences.color_scheme) {
            (false, ColorScheme::Light) => Mode::Light,
            (false, ColorScheme::Dark) => Mode::Dark,
            (true, ColorScheme::Light) => Mode::HighContrastLight,
            (true, ColorScheme::Dark) => Mode::HighContrastDark,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Mode::Dark | Mode::HighContrastDark)
    }

    pub fn is_high_contrast(self) -> bool {
        matches!(self, Mode::HighContrastLight | Mode::HighContrastDark)
    }
}

/// Every token a theme defines. Build Vitral's own with [`Theme::vitral`] or
/// [`Theme::from_preferences`], then change any field to adjust it.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub variant: Variant,
    pub mode: Mode,
    pub colors: ColorRoles,
    pub shape: Shape,
    pub spacing: Spacing,
    pub typography: Typography,
    pub elevation: Elevation,
    pub materials: Materials,
    pub motion: Motion,
}

impl Default for Theme {
    fn default() -> Self {
        Theme::vitral(Variant::default(), Mode::default())
    }
}

fn hex(value: &str) -> Color {
    // Only called with the literals below, which are all valid.
    Color::from_hex(value).unwrap_or(Color::BLACK)
}

impl Theme {
    /// Vitral's own theme.
    pub fn vitral(variant: Variant, mode: Mode) -> Self {
        let mut colors = colors(mode);
        if variant == Variant::Glass && !mode.is_high_contrast() {
            colors.muted_text = hex(if mode.is_dark() { "#ccd1da" } else { "#383d47" });
        }
        colors.selection = selection(colors.selection, &colors, mode);
        Self {
            variant,
            mode,
            materials: materials(variant, mode, &colors),
            shape: shape(variant, mode),
            spacing: Spacing {
                steps: [2.0, 4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0],
            },
            typography: typography(),
            elevation: elevation(variant, mode),
            motion: Motion {
                fast: Duration::from_millis(100),
                normal: Duration::from_millis(200),
                slow: Duration::from_millis(350),
                caret_blink: Duration::from_millis(530),
                standard: Easing::new(0.2, 0.0, 0.0, 1.0),
                enter: Easing::new(0.0, 0.0, 0.2, 1.0),
                exit: Easing::new(0.4, 0.0, 1.0, 1.0),
            },
            colors,
        }
    }

    /// Vitral's own theme in `variant`, following the user's system preferences: light or
    /// dark, high contrast, accent color, interface font, text size and reduced motion.
    pub fn from_preferences(variant: Variant, preferences: &SystemPreferences) -> Self {
        let preferences = preferences.clone().sanitized();
        Theme::vitral(variant, Mode::from_preferences(&preferences)).with_preferences(&preferences)
    }

    /// Applies the user's system preferences (accent color, interface font, text size,
    /// reduced motion and reduced transparency) to this theme.
    pub fn with_preferences(mut self, preferences: &SystemPreferences) -> Self {
        let preferences = preferences.clone().sanitized();
        // High contrast keeps its own accent: a system accent could weaken it.
        if let Some(accent) = preferences.accent
            && !self.mode.is_high_contrast()
        {
            self = self.with_accent(accent);
        }
        if let Some(family) = preferences.font_family {
            self.typography = self.typography.with_family(FontFamily::Named(family));
        }
        self.typography = self.typography.scaled(preferences.text_scale);
        if preferences.reduce_motion {
            self.motion = self.motion.reduced();
        }
        if preferences.reduce_transparency {
            self.materials = self.materials.opaque();
        }
        self
    }

    /// The same theme with another accent color. The accent is adjusted, if needed, so it
    /// stands out from the surfaces, and the text on it is black or white, whichever reads
    /// better; the focus ring and the selection follow it.
    pub fn with_accent(mut self, accent: Color) -> Self {
        let accent = accent.with_alpha(1.0);
        let surface = self.colors.surface;
        let mut accent = with_contrast(accent, surface, 3.0);
        accent = with_contrast(accent, self.colors.raised_surface, 3.0);
        // Text on the accent must read; when neither black nor white does, move the accent.
        if contrast_ratio(readable_on(accent), accent) < 4.5 {
            accent = with_contrast(accent, readable_on(accent), 4.5);
        }
        self.colors.accent = accent;
        self.colors.accent_text = readable_on(accent);
        self.colors.focus_ring = accent;
        self.colors.selection = selection(
            accent.with_alpha(selection_alpha(self.mode)),
            &self.colors,
            self.mode,
        );
        self
    }
}

fn selection_alpha(mode: Mode) -> f32 {
    if mode.is_dark() { 0.45 } else { 0.3 }
}

/// `color` made lighter, if needed, so selected text stays readable over it.
fn selection(color: Color, colors: &ColorRoles, mode: Mode) -> Color {
    let minimum = if mode.is_high_contrast() { 7.0 } else { 4.5 };
    let readable = |alpha: f32| {
        let shown = composite(color.with_alpha(alpha), colors.surface);
        contrast_ratio(colors.text, shown) >= minimum
    };
    let mut alpha = color.a;
    while alpha > 0.1 && !readable(alpha) {
        alpha -= 0.05;
    }
    color.with_alpha(alpha.max(0.1))
}

fn palette(colors: [&str; 8]) -> [Color; 8] {
    colors.map(hex)
}

fn colors(mode: Mode) -> ColorRoles {
    match mode {
        Mode::Light => {
            let accent = hex("#2563d9");
            ColorRoles {
                surface: hex("#ffffff"),
                raised_surface: hex("#f5f6f8"),
                text: hex("#1b1d22"),
                muted_text: hex("#5b616e"),
                accent,
                accent_text: Color::WHITE,
                border: hex("#d3d7de"),
                control_border: hex("#767d89"),
                danger_text: hex("#ffffff"),
                disabled_text: hex("#858b95"),
                disabled_surface: hex("#eceef1"),
                disabled_border: hex("#d3d7de"),
                focus_ring: accent,
                danger: hex("#c42b2b"),
                warning: hex("#9a5b00"),
                success: hex("#24773a"),
                selection: accent.with_alpha(selection_alpha(mode)),
                scrollbar: hex("#1b1d22").with_alpha(0.35),
                data: palette([
                    "#2463d9", "#c4530d", "#0f7f7a", "#7c3fd1", "#c2306b", "#6b7512", "#8a5a2b",
                    "#4f6a8a",
                ]),
            }
        }
        Mode::Dark => {
            let accent = hex("#6f9bff");
            ColorRoles {
                surface: hex("#16181d"),
                raised_surface: hex("#1f2229"),
                text: hex("#e8eaee"),
                muted_text: hex("#a2a8b3"),
                accent,
                accent_text: hex("#0b0d12"),
                border: hex("#353a45"),
                control_border: hex("#767d8a"),
                danger_text: hex("#0b0d12"),
                disabled_text: hex("#767c87"),
                disabled_surface: hex("#24272e"),
                disabled_border: hex("#353a45"),
                focus_ring: accent,
                danger: hex("#ff7070"),
                warning: hex("#f0b44c"),
                success: hex("#5cc97b"),
                selection: accent.with_alpha(selection_alpha(mode)),
                scrollbar: hex("#e8eaee").with_alpha(0.35),
                data: palette([
                    "#6f9bff", "#ff9a4d", "#3fcfa8", "#b98cff", "#ff6fa5", "#c9d34a", "#d9a066",
                    "#9fb4d0",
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
            control_border: hex("#000000"),
            danger_text: hex("#ffffff"),
            disabled_text: hex("#595959"),
            disabled_surface: hex("#ebebeb"),
            disabled_border: hex("#595959"),
            focus_ring: hex("#0037b3"),
            danger: hex("#9e0000"),
            warning: hex("#6b3d00"),
            success: hex("#004d14"),
            selection: hex("#0037b3").with_alpha(0.35),
            scrollbar: Color::BLACK.with_alpha(0.7),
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
            control_border: hex("#ffffff"),
            danger_text: hex("#000000"),
            disabled_text: hex("#a6a6a6"),
            disabled_surface: hex("#1c1c1c"),
            disabled_border: hex("#a6a6a6"),
            focus_ring: hex("#ffd400"),
            danger: hex("#ff8080"),
            warning: hex("#ffd400"),
            success: hex("#7dff9b"),
            selection: hex("#ffd400").with_alpha(0.45),
            scrollbar: Color::WHITE.with_alpha(0.7),
            data: palette([
                "#ffd400", "#66d9ff", "#7dff9b", "#ff9eff", "#ff8080", "#ffffff", "#ffb366",
                "#b3b3ff",
            ]),
        },
    }
}

fn shape(variant: Variant, mode: Mode) -> Shape {
    let radii = match variant {
        Variant::Neutral => Radii {
            small: 3.0,
            medium: 5.0,
            large: 8.0,
        },
        Variant::Balanced => Radii {
            small: 4.0,
            medium: 7.0,
            large: 12.0,
        },
        Variant::Glass => Radii {
            small: 6.0,
            medium: 10.0,
            large: 16.0,
        },
    };
    let strong = mode.is_high_contrast();
    Shape {
        radii,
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
        display: style(32.0, 700, 1.15),
        title: style(22.0, 600, 1.25),
        heading: style(17.0, 600, 1.3),
        body: style(14.0, 400, 1.45),
        label: style(13.0, 500, 1.3),
        caption: style(12.0, 400, 1.35),
        code: TextStyle {
            family: FontFamily::Monospace,
            ..style(13.0, 400, 1.45)
        },
    }
}

fn elevation(variant: Variant, mode: Mode) -> Elevation {
    // Shadows read poorly on dark and high-contrast surfaces, where borders carry depth.
    let strength = match (mode, variant) {
        (Mode::HighContrastLight | Mode::HighContrastDark, _) => 0.0,
        (Mode::Dark, _) => 0.5,
        (_, Variant::Neutral) => 0.12,
        (_, Variant::Balanced) => 0.16,
        (_, Variant::Glass) => 0.2,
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
            shadow(1.0, 3.0, 1.0),
            shadow(3.0, 8.0, 1.0),
            shadow(8.0, 20.0, 1.1),
            shadow(16.0, 40.0, 1.3),
        ],
    }
}

fn materials(variant: Variant, mode: Mode, colors: &ColorRoles) -> Materials {
    let opaque = Materials {
        base: Material::Opaque(colors.surface),
        raised: Material::Opaque(colors.raised_surface),
        floating: Material::Opaque(colors.raised_surface),
        overlay: Material::Opaque(colors.raised_surface),
    };
    // The tints are solid enough that text reads over anything behind them, even plain
    // black or white, which the tests check. High contrast never uses translucency: what
    // shows through would lower the contrast.
    if mode.is_high_contrast() {
        return opaque;
    }
    let glass = |color: Color, alpha: f32, blur: f32| Material::Translucent {
        tint: color.with_alpha(alpha),
        blur,
    };
    match variant {
        Variant::Neutral => opaque,
        Variant::Balanced => {
            let alpha = if mode.is_dark() { 0.9 } else { 0.92 };
            Materials {
                floating: glass(colors.raised_surface, alpha, 24.0),
                overlay: glass(colors.raised_surface, alpha + 0.02, 32.0),
                ..opaque
            }
        }
        Variant::Glass => {
            let alpha = if mode.is_dark() { 0.8 } else { 0.74 };
            Materials {
                base: glass(colors.surface, alpha + 0.04, 40.0),
                raised: glass(colors.raised_surface, alpha, 30.0),
                floating: glass(colors.raised_surface, alpha + 0.02, 30.0),
                overlay: glass(colors.raised_surface, alpha + 0.04, 40.0),
            }
        }
    }
}

/// The least contrast of what identifies a control or a state, as WCAG asks of graphics.
const GRAPHIC_CONTRAST: f32 = 3.0;
/// The least contrast of disabled text, which WCAG exempts, so it stays legible.
const DISABLED_CONTRAST: f32 = 2.0;

/// Checks the colors of a theme and returns the pairs that contrast too little, as
/// `(foreground role, background role, ratio)`. Text must reach `minimum`; control
/// outlines and the accent must reach 3:1 against the surfaces, and disabled text 2:1.
/// Used by tests and by applications that build their own palettes.
pub fn contrast_problems(
    colors: &ColorRoles,
    minimum: f32,
) -> Vec<(&'static str, &'static str, f32)> {
    let texts = [
        ("text", colors.text),
        ("muted_text", colors.muted_text),
        ("danger", colors.danger),
        ("warning", colors.warning),
        ("success", colors.success),
    ];
    let surfaces = [
        ("surface", colors.surface),
        ("raised_surface", colors.raised_surface),
    ];
    let mut problems = Vec::new();
    for (text_name, text) in texts {
        for (surface_name, surface) in surfaces {
            let ratio = contrast_ratio(text, surface);
            if ratio < minimum {
                problems.push((text_name, surface_name, ratio));
            }
        }
    }
    let graphics = [
        ("control_border", colors.control_border),
        ("accent", colors.accent),
    ];
    for (name, color) in graphics {
        for (surface_name, surface) in surfaces {
            let ratio = contrast_ratio(color, surface);
            if ratio < GRAPHIC_CONTRAST {
                problems.push((name, surface_name, ratio));
            }
        }
    }
    let pairs = [
        (
            ("accent_text", colors.accent_text),
            ("accent", colors.accent),
            minimum,
        ),
        (
            ("danger_text", colors.danger_text),
            ("danger", colors.danger),
            minimum,
        ),
        (
            ("disabled_text", colors.disabled_text),
            ("disabled_surface", colors.disabled_surface),
            DISABLED_CONTRAST,
        ),
    ];
    for ((text_name, text), (back_name, back), least) in pairs {
        let ratio = contrast_ratio(text, back);
        if ratio < least {
            problems.push((text_name, back_name, ratio));
        }
    }
    // Selected text keeps the normal text color over the translucent selection.
    let selected = composite(colors.selection, colors.surface);
    let on_selection = contrast_ratio(colors.text, selected);
    if on_selection < minimum {
        problems.push(("text", "selection", on_selection));
    }
    problems
}

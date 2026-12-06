//! The token groups every theme is made of.

use std::time::Duration;
use vitral_core::{Color, Shadow};
use vitral_text::{FontFamily, TextStyle};

/// Colors by the role they play, not by hue, so the same component reads well in every theme.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorRoles {
    /// The background of windows and content.
    pub surface: Color,
    /// Areas above the surface, such as cards, sidebars and inputs.
    pub raised_surface: Color,
    pub text: Color,
    /// Secondary text, such as hints, captions and placeholders.
    pub muted_text: Color,
    /// The color of primary actions and selected states.
    pub accent: Color,
    /// Text and icons drawn on the accent color.
    pub accent_text: Color,
    /// Lines that separate or outline.
    pub border: Color,
    /// The outline that identifies a control, such as a check box or a text field, with a
    /// contrast of at least 3:1 against the surfaces.
    pub control_border: Color,
    /// The ring around the element that has keyboard focus.
    pub focus_ring: Color,
    pub danger: Color,
    /// Text and icons drawn on the danger color.
    pub danger_text: Color,
    pub warning: Color,
    pub success: Color,
    /// The highlight behind selected text, usually translucent so the text stays readable.
    pub selection: Color,
    /// The thumb of a scrollbar.
    pub scrollbar: Color,
    /// Text of controls that ignore input. Dimmed, and still legible: at least 2:1 against
    /// the disabled surface.
    pub disabled_text: Color,
    /// The fill of controls that ignore input.
    pub disabled_surface: Color,
    pub disabled_border: Color,
    /// Colors for data that must be told apart, such as the series of a chart, in the order
    /// they are used. Each has a contrast of at least 4.5:1 against the surface.
    pub data: [Color; 8],
}

/// Corner radii, from small controls to large panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// Small parts, such as checkboxes and tags.
    pub small: f32,
    /// Controls, such as buttons and fields.
    pub medium: f32,
    /// Containers, such as cards, menus and dialogs.
    pub large: f32,
}

/// Corners, border widths and the focus ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub radii: Radii,
    /// The usual border width.
    pub border_width: f32,
    /// A heavier border, such as the outline of a focused field.
    pub strong_border_width: f32,
    pub focus_ring_width: f32,
    /// Space between an element and its focus ring.
    pub focus_ring_offset: f32,
    /// The thickness of a scrollbar thumb.
    pub scrollbar_width: f32,
}

/// Spacing steps, from tight to loose, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub steps: [f32; 8],
}

impl Spacing {
    /// Step `level`, from 0 (the tightest) to 7; higher levels give the loosest.
    pub fn step(&self, level: usize) -> f32 {
        self.steps[level.min(self.steps.len() - 1)]
    }
}

/// The role a piece of text plays, which decides its style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextRole {
    /// Very large text, such as a hero number on a dashboard.
    Display,
    /// The title of a window, page or dialog.
    Title,
    /// A section heading.
    Heading,
    /// Running text.
    Body,
    /// Text on controls, such as buttons and field labels.
    Label,
    /// Small secondary text.
    Caption,
    /// Monospaced text, such as values, identifiers or code.
    Code,
}

/// The text style of each role.
#[derive(Clone, Debug, PartialEq)]
pub struct Typography {
    pub display: TextStyle,
    pub title: TextStyle,
    pub heading: TextStyle,
    pub body: TextStyle,
    pub label: TextStyle,
    pub caption: TextStyle,
    pub code: TextStyle,
}

impl Typography {
    pub fn style(&self, role: TextRole) -> &TextStyle {
        match role {
            TextRole::Display => &self.display,
            TextRole::Title => &self.title,
            TextRole::Heading => &self.heading,
            TextRole::Body => &self.body,
            TextRole::Label => &self.label,
            TextRole::Caption => &self.caption,
            TextRole::Code => &self.code,
        }
    }

    fn roles_mut(&mut self) -> [(TextRole, &mut TextStyle); 7] {
        [
            (TextRole::Display, &mut self.display),
            (TextRole::Title, &mut self.title),
            (TextRole::Heading, &mut self.heading),
            (TextRole::Body, &mut self.body),
            (TextRole::Label, &mut self.label),
            (TextRole::Caption, &mut self.caption),
            (TextRole::Code, &mut self.code),
        ]
    }

    /// Multiplies every size by `scale`, for the system's text size preference.
    pub fn scaled(mut self, scale: f32) -> Self {
        if scale.is_finite() && scale > 0.0 {
            for (_, style) in self.roles_mut() {
                style.size *= scale;
            }
        }
        self
    }

    /// Uses `family` for every role except [`TextRole::Code`], which stays monospaced.
    pub fn with_family(mut self, family: FontFamily) -> Self {
        for (role, style) in self.roles_mut() {
            if role != TextRole::Code {
                style.family = family.clone();
            }
        }
        self
    }
}

/// Shadows by elevation: level 0 is flat, higher levels float further above the surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevation {
    pub levels: [Option<Shadow>; 5],
}

impl Elevation {
    /// The shadow of `level`, from 0 to 4; higher levels give the highest.
    pub fn shadow(&self, level: usize) -> Option<Shadow> {
        self.levels[level.min(self.levels.len() - 1)]
    }
}

/// How a surface is filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    Opaque(Color),
    /// A tint over the blurred content behind the surface. `blur` is the radius in logical
    /// pixels.
    Translucent {
        tint: Color,
        blur: f32,
    },
}

impl Material {
    /// The color to use where translucency is not available: the tint, made opaque.
    pub fn fallback(self) -> Color {
        match self {
            Material::Opaque(color) => color,
            Material::Translucent { tint, .. } => tint.with_alpha(1.0),
        }
    }

    pub fn is_translucent(self) -> bool {
        matches!(self, Material::Translucent { .. })
    }
}

/// A level of the interface, from the window background to what floats above everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    /// The window background.
    Base,
    /// Panels and cards on the base.
    Raised,
    /// Menus, popups and toasts.
    Floating,
    /// Dialogs and what covers the interface while they are open.
    Overlay,
}

/// The material of each layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Materials {
    pub base: Material,
    pub raised: Material,
    pub floating: Material,
    pub overlay: Material,
}

impl Materials {
    /// Every surface made opaque, with its tint's color.
    pub fn opaque(self) -> Self {
        let solid = |material: Material| Material::Opaque(material.fallback());
        Self {
            base: solid(self.base),
            raised: solid(self.raised),
            floating: solid(self.floating),
            overlay: solid(self.overlay),
        }
    }

    pub fn get(&self, layer: Layer) -> Material {
        match layer {
            Layer::Base => self.base,
            Layer::Raised => self.raised,
            Layer::Floating => self.floating,
            Layer::Overlay => self.overlay,
        }
    }
}

/// A cubic Bézier easing curve from (0, 0) to (1, 1) through two control points, as in CSS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Easing {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Easing {
    pub const LINEAR: Easing = Easing::new(0.0, 0.0, 1.0, 1.0);

    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    /// The progress of the animation at time `t`, both from 0 to 1.
    pub fn apply(self, t: f32) -> f32 {
        if !t.is_finite() || t <= 0.0 {
            return 0.0;
        }
        if t >= 1.0 {
            return 1.0;
        }
        let (x1, x2) = (self.x1.clamp(0.0, 1.0), self.x2.clamp(0.0, 1.0));
        let bezier = |a: f32, b: f32, s: f32| {
            let inverse = 1.0 - s;
            3.0 * inverse * inverse * s * a + 3.0 * inverse * s * s * b + s * s * s
        };
        // Find the curve parameter whose x is `t` by bisection, which always converges.
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..32 {
            let middle = (low + high) / 2.0;
            if bezier(x1, x2, middle) < t {
                low = middle;
            } else {
                high = middle;
            }
        }
        bezier(self.y1, self.y2, (low + high) / 2.0)
    }
}

/// How long changes take and how they move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Small changes, such as a hover color.
    pub fast: Duration,
    /// Most transitions, such as a switch moving.
    pub normal: Duration,
    /// Large movements, such as a panel sliding in.
    pub slow: Duration,
    /// How the caret blinks: shown and hidden for this long each. Zero keeps it shown.
    pub caret_blink: Duration,
    /// For things that move from one place to another on screen.
    pub standard: Easing,
    /// For things that appear.
    pub enter: Easing,
    /// For things that leave.
    pub exit: Easing,
}

impl Motion {
    /// The same motion with every duration at zero, for users who asked for less motion.
    pub fn reduced(self) -> Self {
        Self {
            fast: Duration::ZERO,
            normal: Duration::ZERO,
            slow: Duration::ZERO,
            caret_blink: Duration::ZERO,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_start_at_zero_and_end_at_one() {
        let ease = Easing::new(0.4, 0.0, 0.2, 1.0);
        assert_eq!(ease.apply(0.0), 0.0);
        assert_eq!(ease.apply(1.0), 1.0);
        assert_eq!(ease.apply(f32::NAN), 0.0);
        let middle = ease.apply(0.5);
        assert!(middle > 0.5 && middle < 1.0, "{middle}");
        assert!((Easing::LINEAR.apply(0.3) - 0.3).abs() < 1e-4);
        let mut previous = 0.0;
        for step in 1..=20 {
            let value = ease.apply(step as f32 / 20.0);
            assert!(value >= previous);
            previous = value;
        }
    }

    #[test]
    fn steps_and_levels_saturate() {
        let spacing = Spacing {
            steps: [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        };
        assert_eq!(spacing.step(3), 3.0);
        assert_eq!(spacing.step(99), 7.0);
        let elevation = Elevation { levels: [None; 5] };
        assert_eq!(elevation.shadow(99), None);
    }

    #[test]
    fn translucent_materials_fall_back_to_their_tint() {
        let tint = Color::WHITE.with_alpha(0.6);
        let material = Material::Translucent { tint, blur: 20.0 };
        assert!(material.is_translucent());
        assert_eq!(material.fallback(), Color::WHITE);
    }
}

//! What the skins share.

use crate::common::ControlState;
use vitral_core::{Color, Outline};
use vitral_reactive::Memo;
use vitral_theme::{Theme, Variant};
use vitral_view::Element;

/// How much a hovered or pressed fill moves toward the text color.
pub(crate) const HOVER_MIX: f32 = 0.08;
pub(crate) const PRESSED_MIX: f32 = 0.16;

/// `color` moved `amount` of the way toward `toward`, keeping its opacity.
pub(crate) fn mix(color: Color, toward: Color, amount: f32) -> Color {
    color.lerp(toward.with_alpha(color.a), amount)
}

/// A subtle luminous border for translucent Glass panels, falling back to the theme's
/// regular border elsewhere.
pub(crate) fn panel_border(theme: &Theme) -> Color {
    if theme.variant != Variant::Glass || theme.mode.is_high_contrast() {
        return theme.colors.border;
    }
    mix(
        theme.colors.border,
        Color::WHITE,
        if theme.mode.is_dark() { 0.22 } else { 0.35 },
    )
}

/// Draws the theme's focus ring around the element while its focus came from the keyboard.
pub(crate) fn focus_ring(element: Element, theme: Memo<Theme>, state: ControlState) -> Element {
    element.outline(move || {
        state.is_focus_visible().then(|| {
            theme.with(|theme| {
                Outline::new(
                    theme.shape.focus_ring_width,
                    theme.shape.focus_ring_offset,
                    theme.colors.focus_ring,
                )
            })
        })
    })
}

/// The height of a single-line control: a line of its label with room around it, so it
/// grows with the user's text size.
pub(crate) fn control_height(theme: &Theme) -> f32 {
    (theme.typography.label.line_height_px() + 2.0 * theme.spacing.step(2)).ceil()
}

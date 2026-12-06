//! Vitral's own look for the color picker, following the window's theme.

use crate::look::{self, AreaParts, PartStyle, PickerParts, StripParts, SwatchParts};
use vitral_core::Edges;
use vitral_layout::{Align, Length};
use vitral_reactive::{Memo, memo};
use vitral_theme::Theme;
use vitral_view::{Element, column, empty, row, use_theme};

fn style() -> Memo<PartStyle> {
    let theme = use_theme();
    memo(move || theme.with(from_theme))
}

fn from_theme(theme: &Theme) -> PartStyle {
    let line = theme.typography.label.line_height_px();
    PartStyle {
        radius: theme.shape.radii.small,
        marker: (line * 0.9).round(),
        strip: (line * 0.7).round(),
        swatch: (line + 4.0).round(),
        focus: theme.colors.focus_ring,
        focus_width: theme.shape.focus_ring_width,
        border: theme.colors.border,
    }
}

/// The saturation and brightness area, with the theme's corners and focus ring.
pub fn area(parts: AreaParts) -> Element {
    look::area(parts, style())
}

/// A hue or opacity strip.
pub fn strip(parts: StripParts) -> Element {
    look::strip(parts, style())
}

/// A swatch.
pub fn swatch(parts: SwatchParts) -> Element {
    look::swatch(parts, style())
}

/// The area on top; the color beside the strips below it; then the fields and swatches.
pub fn picker(parts: PickerParts) -> Element {
    let theme = use_theme();
    let PickerParts {
        area,
        hue,
        alpha,
        color,
        fields,
        swatches,
    } = parts;
    let gap = move || theme.with(|theme| theme.spacing.step(2));
    let preview = look::color_square(
        move || color.get(),
        move || theme.with(|theme| (theme.typography.label.line_height_px() * 2.2).round()),
        move || theme.with(|theme| theme.shape.radii.medium),
    );
    column((
        area.height(Length::Px(176.0)),
        row((
            preview,
            column((hue, alpha.unwrap_or_else(empty)))
                .gap(gap)
                .grow(1.0),
        ))
        .gap(gap)
        .align_items(Align::Center),
        fields,
        swatches.unwrap_or_else(empty),
    ))
    .gap(move || theme.with(|theme| theme.spacing.step(3)))
    .padding(move || Edges::all(theme.with(|theme| theme.spacing.step(1))))
    .min_width(Length::Px(260.0))
}

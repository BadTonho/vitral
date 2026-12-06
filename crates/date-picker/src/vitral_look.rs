//! Vitral's own look for the calendar, following the window's theme.

use crate::look::{CalendarParts, DayParts};
use vitral_core::{Border, Color, Corners, Edges, Outline};
use vitral_layout::{Align, Justify, Length};
use vitral_reactive::memo;
use vitral_view::{CursorIcon, Element, column, container, row, use_theme};

/// The side of a day: a line of the label with room around it, so it grows with the
/// user's text size.
fn day_size(theme: &vitral_theme::Theme) -> f32 {
    (theme.typography.label.line_height_px() + 2.0 * theme.spacing.step(2)).ceil()
}

const HOVER_MIX: f32 = 0.08;
const PRESSED_MIX: f32 = 0.16;

fn mix(color: Color, toward: Color, amount: f32) -> Color {
    color.lerp(toward.with_alpha(color.a), amount)
}

/// A day: a rounded square, filled with the accent while chosen, ringed while today.
pub fn day(parts: DayParts) -> Element {
    let theme = use_theme();
    let DayParts {
        label,
        interaction,
        selected,
        today,
        outside,
        disabled,
    } = parts;
    let size = memo(move || theme.with(day_size));
    let label = label.color(move || {
        theme.with(|theme| {
            let colors = &theme.colors;
            if disabled.get() {
                colors.disabled_text
            } else if selected.get() {
                colors.accent_text
            } else if outside.get() {
                colors.muted_text
            } else {
                colors.text
            }
        })
    });
    container(label)
        .height(move || Length::Px(size.get()))
        .min_width(move || Length::Px(size.get()))
        .align_items(Align::Center)
        .justify(Justify::Center)
        .corner_radius(move || Corners::all(theme.with(|theme| theme.shape.radii.medium)))
        .background(move || {
            theme.with(|theme| {
                let colors = &theme.colors;
                let shade = if disabled.get() {
                    0.0
                } else if interaction.is_pressed() {
                    PRESSED_MIX
                } else if interaction.is_hovered() {
                    HOVER_MIX
                } else {
                    0.0
                };
                if selected.get() {
                    mix(colors.accent, colors.text, shade)
                } else {
                    colors.text.with_alpha(shade)
                }
            })
        })
        .border(move || {
            theme.with(|theme| {
                if today.get() && !selected.get() {
                    Border::new(theme.shape.border_width.max(1.0), theme.colors.accent)
                } else {
                    Border::new(0.0, Color::TRANSPARENT)
                }
            })
        })
        .outline(move || {
            interaction.is_focus_visible().then(|| {
                theme.with(|theme| {
                    Outline::new(
                        theme.shape.focus_ring_width,
                        theme.shape.focus_ring_offset,
                        theme.colors.focus_ring,
                    )
                })
            })
        })
        .cursor(move || {
            if disabled.get() {
                CursorIcon::Default
            } else {
                CursorIcon::Pointer
            }
        })
}

/// The month's heading between its buttons, the names of the days, then the weeks.
pub fn calendar(parts: CalendarParts) -> Element {
    let theme = use_theme();
    let CalendarParts {
        previous,
        title,
        next,
        weekdays,
        days,
    } = parts;
    let gap = move || theme.with(|theme| theme.spacing.step(1));
    column((
        row((
            previous,
            container(title).grow(1.0).align_items(Align::Center),
            next,
        ))
        .align_items(Align::Center)
        .gap(gap),
        weekdays
            .color(move || theme.with(|theme| theme.colors.muted_text))
            .padding(move || Edges::all(theme.with(|theme| theme.spacing.step(1)))),
        days.row_gap(gap),
    ))
    .gap(move || theme.with(|theme| theme.spacing.step(2)))
    .min_width(move || Length::Px(theme.with(|theme| day_size(theme) * 7.0)))
}

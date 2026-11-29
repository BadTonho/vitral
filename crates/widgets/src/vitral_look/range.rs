//! Vitral's sliders and progress bars.

use super::style::{HOVER_MIX, PRESSED_MIX, focus_ring, mix};
use crate::{look::Skin, progress::ProgressParts, slider::SliderParts};
use vitral_core::{Border, Color, Corners};
use vitral_layout::{Align, Length};
use vitral_reactive::memo;
use vitral_theme::{StateStyle, Theme, readable_on};
use vitral_view::{CursorIcon, Element, Orientation, column, empty, row, use_theme};

/// How a slider appears in each state.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderStyle {
    /// The part of the track up to the value.
    pub fill: StateStyle<Color>,
    /// The rest of the track.
    pub rest: StateStyle<Color>,
    pub thumb: StateStyle<Color>,
    pub thumb_border: StateStyle<Color>,
    pub thumb_size: f32,
    pub track_thickness: f32,
    /// The shortest the slider gets along its track.
    pub min_length: f32,
}

impl SliderStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let thumb = colors.surface;
        SliderStyle {
            fill: StateStyle::new(colors.accent).disabled(colors.disabled_text),
            rest: StateStyle::new(colors.control_border).disabled(colors.disabled_border),
            thumb: StateStyle::new(thumb)
                .hovered(mix(thumb, colors.text, HOVER_MIX))
                .pressed(mix(thumb, colors.text, PRESSED_MIX))
                .disabled(colors.disabled_surface),
            thumb_border: StateStyle::new(colors.accent)
                .pressed(mix(
                    colors.accent,
                    readable_on(colors.accent_text),
                    PRESSED_MIX,
                ))
                .disabled(colors.disabled_text),
            thumb_size: (theme.typography.label.line_height_px() + 1.0).round(),
            track_thickness: 4.0,
            min_length: 120.0,
        }
    }
}

fn draw_slider(parts: SliderParts, style: impl Fn(&Theme) -> SliderStyle + 'static) -> Element {
    let SliderParts {
        state,
        fraction,
        orientation,
        track,
        thumb,
    } = parts;
    let theme = use_theme();
    let style = memo(move || theme.with(|theme| style(theme)));
    let vertical = orientation == Orientation::Vertical;
    let thickness = move || Length::Px(style.with(|style| style.track_thickness));
    let thumb_side = move || Length::Px(style.with(|style| style.thumb_size));
    // The two parts of the track share the free space by how far the value is.
    let part = move |filled: bool| {
        let bar = empty()
            .basis(Length::Px(0.0))
            .grow(move || {
                let fraction = fraction.get();
                if filled { fraction } else { 1.0 - fraction }
            })
            .corner_radius(move || Corners::all(style.with(|style| style.track_thickness)))
            .background(move || {
                style.with(|style| {
                    let color = if filled { &style.fill } else { &style.rest };
                    *color.resolve(state.get())
                })
            });
        if vertical {
            bar.width(thickness)
        } else {
            bar.height(thickness)
        }
    };
    let knob = empty()
        .element_ref(thumb)
        .width(thumb_side)
        .height(thumb_side)
        .shrink(0.0)
        .corner_radius(move || Corners::all(style.with(|style| style.thumb_size)))
        .background(move || style.with(|style| *style.thumb.resolve(state.get())))
        .border(move || {
            style.with(|style| Border::new(2.0, *style.thumb_border.resolve(state.get())))
        })
        .shadow(move || theme.with(|theme| theme.elevation.shadow(1)));
    let knob = focus_ring(knob, theme, state);
    let min_length = move || Length::Px(style.with(|style| style.min_length));
    let body = if vertical {
        column((part(false), knob, part(true)))
            .width(thumb_side)
            .min_height(min_length)
    } else {
        row((part(true), knob, part(false)))
            .height(thumb_side)
            .min_width(min_length)
    };
    body.align_items(Align::Center)
        .element_ref(track)
        .cursor(move || {
            if state.is_disabled() {
                CursorIcon::Default
            } else {
                CursorIcon::Pointer
            }
        })
}

/// Vitral's slider.
pub fn slider(parts: SliderParts) -> Element {
    draw_slider(parts, SliderStyle::from_theme)
}

/// Vitral's slider with a style of your own for each theme.
pub fn slider_with(
    style: impl Fn(&Theme) -> SliderStyle + Clone + 'static,
) -> impl Skin<SliderParts> {
    move |parts| draw_slider(parts, style.clone())
}

/// How a progress bar appears.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressStyle {
    pub fill: Color,
    pub track: Color,
    pub thickness: f32,
    pub min_length: f32,
}

impl ProgressStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        ProgressStyle {
            fill: colors.accent,
            track: mix(colors.surface, colors.control_border, 0.45),
            thickness: 6.0,
            min_length: 120.0,
        }
    }
}

/// How many pieces show an unknown amount, with as many gaps between them.
const SEGMENTS: usize = 12;

fn draw_progress(
    parts: ProgressParts,
    style: impl Fn(&Theme) -> ProgressStyle + 'static,
) -> Element {
    let ProgressParts { fraction } = parts;
    let theme = use_theme();
    let style = memo(move || theme.with(|theme| style(theme)));
    let radius = move || Corners::all(style.with(|style| style.thickness));
    let fill = move || style.with(|style| style.fill);
    let share = move |done: bool| {
        move || {
            let fraction = fraction.get().unwrap_or(0.0);
            if done { fraction } else { 1.0 - fraction }
        }
    };
    let known = row((
        empty()
            .basis(Length::Px(0.0))
            .grow(share(true))
            .background(fill)
            .corner_radius(radius),
        empty().basis(Length::Px(0.0)).grow(share(false)),
    ))
    .grow(1.0)
    .hidden(move || fraction.get().is_none());
    // Evenly spaced pieces along the whole track cannot be read as an amount done.
    let pieces: Vec<Element> = (0..SEGMENTS)
        .map(|_| {
            empty()
                .basis(Length::Px(0.0))
                .grow(1.0)
                .background(fill)
                .corner_radius(radius)
        })
        .collect();
    let unknown = row(pieces)
        .grow(1.0)
        .gap(move || style.with(|style| style.thickness))
        .hidden(move || fraction.get().is_some());
    row((known, unknown))
        .height(move || Length::Px(style.with(|style| style.thickness)))
        .min_width(move || Length::Px(style.with(|style| style.min_length)))
        .background(move || style.with(|style| style.track))
        .corner_radius(radius)
}

/// Vitral's progress bar.
pub fn progress_bar(parts: ProgressParts) -> Element {
    draw_progress(parts, ProgressStyle::from_theme)
}

/// Vitral's progress bar with a style of your own for each theme.
pub fn progress_bar_with(
    style: impl Fn(&Theme) -> ProgressStyle + Clone + 'static,
) -> impl Skin<ProgressParts> {
    move |parts| draw_progress(parts, style.clone())
}

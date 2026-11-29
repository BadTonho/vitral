//! Vitral's check boxes, switches and radio buttons.

use super::style::{HOVER_MIX, PRESSED_MIX, focus_ring, mix};
use crate::{
    common::ControlState,
    look::Skin,
    toggle::{CheckboxParts, RadioGroupParts, RadioParts, SwitchParts},
};
use vitral_core::{Border, Color, Corners, Point};
use vitral_layout::{Align, Length};
use vitral_reactive::{Memo, memo};
use vitral_text::TextStyle;
use vitral_theme::{StateStyle, Theme, readable_on};
use vitral_view::{CursorIcon, Element, Toggled, column, container, empty, row, stroke, use_theme};

/// How a check box, a switch or a radio button appears in each state. The indicator is the
/// box, the circle or the track; the mark is the check, the dot or the knob.
#[derive(Clone, Debug, PartialEq)]
pub struct ToggleStyle {
    /// The fill of the indicator while off.
    pub fill: StateStyle<Color>,
    /// The fill of the indicator while on or mixed.
    pub fill_on: StateStyle<Color>,
    pub border: StateStyle<Color>,
    pub border_on: StateStyle<Color>,
    /// The mark while on or mixed.
    pub mark: StateStyle<Color>,
    /// The knob of a switch that is off.
    pub knob_off: StateStyle<Color>,
    pub text: StateStyle<Color>,
    /// The side of a check box or radio button, and the height of a switch's track.
    pub size: f32,
    pub border_width: f32,
    /// The corner radius of a check box.
    pub radius: f32,
    /// The space between the indicator and the content.
    pub gap: f32,
    pub text_style: TextStyle,
}

impl ToggleStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let off = colors.surface;
        let on_shade = |amount: f32| mix(colors.accent, readable_on(colors.accent_text), amount);
        ToggleStyle {
            fill: StateStyle::new(off)
                .hovered(mix(off, colors.text, HOVER_MIX))
                .pressed(mix(off, colors.text, PRESSED_MIX))
                .disabled(colors.disabled_surface),
            fill_on: StateStyle::new(colors.accent)
                .hovered(on_shade(HOVER_MIX))
                .pressed(on_shade(PRESSED_MIX))
                .disabled(colors.disabled_text),
            border: StateStyle::new(colors.control_border).disabled(colors.disabled_border),
            border_on: StateStyle::new(colors.accent).disabled(colors.disabled_text),
            mark: StateStyle::new(colors.accent_text).disabled(colors.disabled_surface),
            knob_off: StateStyle::new(colors.control_border).disabled(colors.disabled_border),
            text: StateStyle::new(colors.text).disabled(colors.disabled_text),
            size: (theme.typography.label.line_height_px() + 1.0).round(),
            border_width: theme.shape.border_width.max(1.5),
            radius: theme.shape.radii.small,
            gap: theme.spacing.step(2),
            text_style: theme.typography.label.clone(),
        }
    }
}

type Style = Memo<ToggleStyle>;

fn style_memo(style: impl Fn(&Theme) -> ToggleStyle + 'static) -> Style {
    let theme = use_theme();
    memo(move || theme.with(|theme| style(theme)))
}

/// The indicator, then the content, in a row that shows the state of the whole control.
fn labelled(
    indicator: Element,
    content: Vec<Element>,
    style: Style,
    state: ControlState,
) -> Element {
    let mut children = vec![indicator];
    children.extend(content);
    row(children)
        .align_items(Align::Center)
        .gap(move || style.with(|style| style.gap))
        .text_style(move || style.with(|style| style.text_style.clone()))
        .color(move || style.with(|style| *style.text.resolve(state.get())))
        .cursor(move || {
            if state.is_disabled() {
                CursorIcon::Default
            } else {
                CursorIcon::Pointer
            }
        })
}

/// A square or round indicator filled according to whether it is on.
fn indicator(
    content: Element,
    on: impl Fn() -> bool + Copy + 'static,
    round: bool,
    style: Style,
    state: ControlState,
) -> Element {
    let side = move || Length::Px(style.with(|style| style.size));
    let element = container(content)
        .align_items(Align::Center)
        .justify(vitral_layout::Justify::Center)
        .width(side)
        .height(side)
        .shrink(0.0)
        .background(move || {
            let on = on();
            style.with(|style| {
                let fill = if on { &style.fill_on } else { &style.fill };
                *fill.resolve(state.get())
            })
        })
        .border(move || {
            let on = on();
            style.with(|style| {
                let border = if on { &style.border_on } else { &style.border };
                Border::new(style.border_width, *border.resolve(state.get()))
            })
        })
        .corner_radius(move || {
            Corners::all(style.with(|style| {
                if round {
                    style.size / 2.0
                } else {
                    style.radius
                }
            }))
        });
    focus_ring(element, use_theme(), state)
}

fn draw_checkbox(parts: CheckboxParts, style: Style) -> Element {
    let CheckboxParts {
        content,
        state,
        checked,
    } = parts;
    let mark_size = move || Length::Px(style.with(|style| (style.size * 0.75).round()));
    let mark = stroke(move || {
        if checked.get() == Toggled::Mixed {
            [
                Point::new(0.18, 0.5),
                Point::new(0.5, 0.5),
                Point::new(0.82, 0.5),
            ]
        } else {
            [
                Point::new(0.14, 0.52),
                Point::new(0.4, 0.76),
                Point::new(0.86, 0.26),
            ]
        }
    })
    .width(mark_size)
    .height(mark_size)
    .stroke_width(2.0)
    .color(move || style.with(|style| *style.mark.resolve(state.get())))
    .hidden(move || checked.get() == Toggled::Off);
    let on = move || checked.get() != Toggled::Off;
    let indicator = indicator(mark, on, false, style, state);
    labelled(indicator, content, style, state)
}

fn draw_radio(parts: RadioParts, style: Style) -> Element {
    let RadioParts {
        content,
        state,
        selected,
    } = parts;
    let dot_size = move || Length::Px(style.with(|style| (style.size * 0.4).round()));
    let dot = empty()
        .width(dot_size)
        .height(dot_size)
        .corner_radius(move || Corners::all(style.with(|style| style.size)))
        .background(move || style.with(|style| *style.mark.resolve(state.get())))
        .hidden(move || !selected.get());
    let indicator = indicator(dot, move || selected.get(), true, style, state);
    labelled(indicator, content, style, state)
}

fn draw_switch(parts: SwitchParts, style: Style) -> Element {
    let SwitchParts { content, state, on } = parts;
    let knob_size = move || Length::Px(style.with(|style| (style.size - 8.0).max(6.0)));
    // The free space before and after the knob moves it from one side to the other.
    let space = move |at_end: bool| {
        empty()
            .basis(Length::Px(0.0))
            .grow(move || if on.get() == at_end { 0.0 } else { 1.0 })
    };
    let knob = empty()
        .width(knob_size)
        .height(knob_size)
        .shrink(0.0)
        .corner_radius(move || Corners::all(style.with(|style| style.size)))
        .background(move || {
            let on = on.get();
            style.with(|style| {
                let color = if on { &style.mark } else { &style.knob_off };
                *color.resolve(state.get())
            })
        });
    let track = indicator(
        row((space(false), knob, space(true)))
            .align_items(Align::Center)
            .grow(1.0)
            .padding(vitral_core::Edges::symmetric(0.0, 4.0)),
        move || on.get(),
        true,
        style,
        state,
    )
    .width(move || Length::Px(style.with(|style| (style.size * 1.8).round())));
    labelled(track, content, style, state)
}

/// Vitral's check box.
pub fn checkbox(parts: CheckboxParts) -> Element {
    draw_checkbox(parts, style_memo(ToggleStyle::from_theme))
}

/// Vitral's check box with a style of your own for each theme.
pub fn checkbox_with(
    style: impl Fn(&Theme) -> ToggleStyle + Clone + 'static,
) -> impl Skin<CheckboxParts> {
    move |parts| draw_checkbox(parts, style_memo(style.clone()))
}

/// Vitral's radio button.
pub fn radio(parts: RadioParts) -> Element {
    draw_radio(parts, style_memo(ToggleStyle::from_theme))
}

/// Vitral's radio button with a style of your own for each theme.
pub fn radio_with(
    style: impl Fn(&Theme) -> ToggleStyle + Clone + 'static,
) -> impl Skin<RadioParts> {
    move |parts| draw_radio(parts, style_memo(style.clone()))
}

/// Vitral's switch.
pub fn switch(parts: SwitchParts) -> Element {
    draw_switch(parts, style_memo(ToggleStyle::from_theme))
}

/// Vitral's switch with a style of your own for each theme.
pub fn switch_with(
    style: impl Fn(&Theme) -> ToggleStyle + Clone + 'static,
) -> impl Skin<SwitchParts> {
    move |parts| draw_switch(parts, style_memo(style.clone()))
}

/// Vitral's radio group: its content, spaced as the theme spaces controls.
pub fn radio_group(parts: RadioGroupParts) -> Element {
    let theme = use_theme();
    column(parts.content).gap(move || theme.with(|theme| theme.spacing.step(2)))
}

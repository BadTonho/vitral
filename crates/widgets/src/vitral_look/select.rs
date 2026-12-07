//! Vitral's selects.

use super::style::{HOVER_MIX, PRESSED_MIX, control_height, focus_ring, mix, panel_border};
use crate::{
    look::Skin,
    select::{SelectListParts, SelectOptionParts, SelectParts},
};
use vitral_core::{Border, Color, Corners, Edges, Outline, Point, Shadow};
use vitral_layout::{Align, Length};
use vitral_reactive::{Memo, memo};
use vitral_text::TextStyle;
use vitral_theme::{Layer, Material, StateStyle, Theme};
use vitral_view::{CursorIcon, Element, ScrollAxes, container, row, stroke, use_theme};

/// How a select, its list and its options appear.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectStyle {
    pub background: StateStyle<Color>,
    pub text: StateStyle<Color>,
    /// The text of the placeholder.
    pub placeholder: Color,
    pub border: StateStyle<Color>,
    pub border_width: f32,
    pub radius: f32,
    pub padding: Edges,
    pub min_height: f32,
    pub min_width: f32,
    pub gap: f32,
    pub list_material: Material,
    pub list_border: Color,
    pub list_radius: f32,
    pub list_padding: Edges,
    pub list_shadow: Option<Shadow>,
    pub list_max_height: f32,
    pub option_background: Color,
    /// The background of the option under the pointer or with focus.
    pub option_highlight: Color,
    /// Optional text and mark color override while an option is highlighted.
    pub highlight_text: Option<Color>,
    pub option_selected: Color,
    pub option_radius: f32,
    pub option_padding: Edges,
    /// The check mark beside the chosen option.
    pub mark: Color,
    pub text_style: TextStyle,
}

impl SelectStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let fill = colors.raised_surface;
        let list = theme.materials.get(Layer::Floating);
        let step = |level| theme.spacing.step(level);
        SelectStyle {
            background: StateStyle::new(fill)
                .hovered(mix(fill, colors.text, HOVER_MIX))
                .pressed(mix(fill, colors.text, PRESSED_MIX))
                .disabled(colors.disabled_surface),
            text: StateStyle::new(colors.text).disabled(colors.disabled_text),
            placeholder: colors.muted_text,
            border: StateStyle::new(colors.control_border).disabled(colors.disabled_border),
            border_width: theme.shape.border_width,
            radius: theme.shape.radii.medium,
            padding: Edges::symmetric(step(1), step(2)),
            min_height: control_height(theme),
            min_width: 160.0,
            gap: step(2),
            list_material: list,
            list_border: panel_border(theme),
            list_radius: theme.shape.radii.large.min(10.0),
            list_padding: Edges::all(step(1)),
            list_shadow: theme.elevation.shadow(3),
            list_max_height: 320.0,
            option_background: Color::TRANSPARENT,
            // Over the list, whatever shows through it.
            option_highlight: colors.text.with_alpha(HOVER_MIX),
            highlight_text: None,
            option_selected: colors.accent.with_alpha(0.14),
            option_radius: theme.shape.radii.small,
            option_padding: Edges::symmetric(step(1), step(2)),
            mark: colors.accent,
            text_style: theme.typography.label.clone(),
        }
    }
}

type Style = Memo<SelectStyle>;

fn style_memo(style: impl Fn(&Theme) -> SelectStyle + 'static) -> Style {
    let theme = use_theme();
    memo(move || theme.with(|theme| style(theme)))
}

fn draw_select(parts: SelectParts, style: Style) -> Element {
    let SelectParts {
        state,
        open,
        display,
        empty,
    } = parts;
    let chevron = stroke(move || {
        let (tip, base) = if open.get() {
            (0.25, 0.75)
        } else {
            (0.75, 0.25)
        };
        [
            Point::new(0.1, base),
            Point::new(0.5, tip),
            Point::new(0.9, base),
        ]
    })
    .size(Length::Px(10.0), Length::Px(8.0))
    .stroke_width(1.5)
    .shrink(0.0);
    let display = container(display)
        .grow(1.0)
        .min_width(Length::Px(0.0))
        .clip()
        .color(move || {
            let empty = empty.get();
            style.with(|style| {
                if empty && !state.is_disabled() {
                    style.placeholder
                } else {
                    *style.text.resolve(state.get())
                }
            })
        });
    let element = row((display, chevron))
        .align_items(Align::Center)
        .gap(move || style.with(|style| style.gap))
        .padding(move || style.with(|style| style.padding))
        .min_width(move || Length::Px(style.with(|style| style.min_width)))
        .min_height(move || Length::Px(style.with(|style| style.min_height)))
        .text_style(move || style.with(|style| style.text_style.clone()))
        .color(move || style.with(|style| *style.text.resolve(state.get())))
        .background(move || style.with(|style| *style.background.resolve(state.get())))
        .border(move || {
            style.with(|style| Border::new(style.border_width, *style.border.resolve(state.get())))
        })
        .corner_radius(move || Corners::all(style.with(|style| style.radius)))
        .cursor(move || {
            if state.is_disabled() {
                CursorIcon::Default
            } else {
                CursorIcon::Pointer
            }
        });
    focus_ring(element, use_theme(), state)
}

fn draw_list(parts: SelectListParts, style: Style) -> Element {
    parts
        .options
        .scroll(ScrollAxes::Vertical)
        .padding(move || style.with(|style| style.list_padding))
        .max_height(move || Length::Px(style.with(|style| style.list_max_height)))
        .text_style(move || style.with(|style| style.text_style.clone()))
        .color(move || style.with(|style| style.text.normal))
        .material(move || style.with(|style| style.list_material))
        .border(move || style.with(|style| Border::new(style.border_width, style.list_border)))
        .corner_radius(move || Corners::all(style.with(|style| style.list_radius)))
        .shadow(move || style.with(|style| style.list_shadow))
}

fn draw_option(parts: SelectOptionParts, style: Style) -> Element {
    let SelectOptionParts {
        content,
        state,
        selected,
    } = parts;
    let highlighted = move || {
        let current = state.get();
        !current.disabled && (current.hovered || current.focused)
    };
    let mark = stroke([
        Point::new(0.14, 0.52),
        Point::new(0.4, 0.76),
        Point::new(0.86, 0.26),
    ])
    .size(Length::Px(12.0), Length::Px(12.0))
    .shrink(0.0)
    .stroke_width(move || if selected.get() { 2.0 } else { 0.0 })
    .color(move || {
        let active = highlighted();
        style.with(|style| {
            if active && let Some(fg) = style.highlight_text {
                fg
            } else {
                style.mark
            }
        })
    });
    let element = row((container(content).grow(1.0), mark))
        .align_items(Align::Center)
        .shrink(0.0)
        .gap(move || style.with(|style| style.gap))
        .padding(move || style.with(|style| style.option_padding))
        .min_height(move || Length::Px(style.with(|style| style.min_height)))
        .corner_radius(move || Corners::all(style.with(|style| style.option_radius)))
        .color(move || {
            let active = highlighted();
            style.with(|style| {
                if active && let Some(fg) = style.highlight_text {
                    fg
                } else {
                    *style.text.resolve(state.get())
                }
            })
        })
        .background(move || {
            let active = highlighted();
            let selected = selected.get();
            style.with(|style| {
                if active {
                    style.option_highlight
                } else if selected {
                    style.option_selected
                } else {
                    style.option_background
                }
            })
        })
        .cursor(CursorIcon::Pointer);
    // Inside the option, where the list does not clip it.
    let theme = use_theme();
    element.outline(move || {
        state.is_focus_visible().then(|| {
            theme.with(|theme| {
                let width = theme.shape.focus_ring_width;
                Outline::new(width, -width, theme.colors.focus_ring)
            })
        })
    })
}

/// Vitral's closed select.
pub fn select(parts: SelectParts) -> Element {
    draw_select(parts, style_memo(SelectStyle::from_theme))
}

/// Vitral's closed select with a style of your own for each theme.
pub fn select_with(
    style: impl Fn(&Theme) -> SelectStyle + Clone + 'static,
) -> impl Skin<SelectParts> {
    move |parts| draw_select(parts, style_memo(style.clone()))
}

/// Vitral's select list.
pub fn select_list(parts: SelectListParts) -> Element {
    draw_list(parts, style_memo(SelectStyle::from_theme))
}

/// Vitral's select list with a style of your own for each theme.
pub fn select_list_with(
    style: impl Fn(&Theme) -> SelectStyle + Clone + 'static,
) -> impl Skin<SelectListParts> {
    move |parts| draw_list(parts, style_memo(style.clone()))
}

/// Vitral's select option.
pub fn select_option(parts: SelectOptionParts) -> Element {
    draw_option(parts, style_memo(SelectStyle::from_theme))
}

/// Vitral's select option with a style of your own for each theme.
pub fn select_option_with(
    style: impl Fn(&Theme) -> SelectStyle + Clone + 'static,
) -> impl Skin<SelectOptionParts> {
    move |parts| draw_option(parts, style_memo(style.clone()))
}

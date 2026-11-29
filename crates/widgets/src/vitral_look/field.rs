//! Vitral's text and number fields.

use super::style::{HOVER_MIX, control_height, mix};
use crate::{look::Skin, number_field::NumberFieldParts, text_field::TextFieldParts};
use vitral_core::{Border, Color, Corners, Edges, Point};
use vitral_layout::{Align, Length};
use vitral_reactive::{Memo, memo};
use vitral_text::TextStyle;
use vitral_theme::{StateStyle, Theme};
use vitral_view::{CursorIcon, Element, column, container, row, stroke, use_theme};

/// How a text or number field appears in each state.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldStyle {
    pub background: StateStyle<Color>,
    pub text: StateStyle<Color>,
    pub border: StateStyle<Color>,
    /// The border while the value is invalid.
    pub invalid_border: Color,
    pub border_width: f32,
    /// The width of the border while the field has focus or is invalid.
    pub strong_border_width: f32,
    pub radius: f32,
    pub padding: Edges,
    pub min_height: f32,
    /// The height of a field with several lines.
    pub multiline_height: f32,
    pub min_width: f32,
    pub gap: f32,
    pub text_style: TextStyle,
}

impl FieldStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let body = theme.typography.body.clone();
        let padding = theme.spacing.step(2);
        FieldStyle {
            background: StateStyle::new(colors.surface).disabled(colors.disabled_surface),
            text: StateStyle::new(colors.text).disabled(colors.disabled_text),
            border: StateStyle::new(colors.control_border)
                .hovered(mix(colors.control_border, colors.text, HOVER_MIX * 3.0))
                .focused(colors.focus_ring)
                .disabled(colors.disabled_border),
            invalid_border: colors.danger,
            border_width: theme.shape.border_width,
            strong_border_width: theme.shape.strong_border_width.max(2.0),
            radius: theme.shape.radii.medium,
            padding: Edges::symmetric(theme.spacing.step(1), padding),
            min_height: control_height(theme),
            multiline_height: (body.line_height_px() * 3.0 + 2.0 * padding).ceil(),
            min_width: 160.0,
            gap: theme.spacing.step(2),
            text_style: body,
        }
    }
}

type Style = Memo<FieldStyle>;

fn style_memo(style: impl Fn(&Theme) -> FieldStyle + 'static) -> Style {
    let theme = use_theme();
    memo(move || theme.with(|theme| style(theme)))
}

fn frame(parts: TextFieldParts, style: Style) -> Element {
    let TextFieldParts {
        input,
        state,
        focused,
        invalid,
        multiline,
        leading,
        trailing,
    } = parts;
    // The text takes the room the other content leaves, and scrolls within it.
    let input = if multiline {
        input.align_self(Align::Stretch)
    } else {
        input
    };
    let mut children = leading;
    children.push(
        input
            .grow(1.0)
            .basis(Length::Px(0.0))
            .min_width(Length::Px(0.0)),
    );
    children.extend(trailing);
    let align = if multiline {
        Align::Start
    } else {
        Align::Center
    };
    row(children)
        .align_items(align)
        .gap(move || style.with(|style| style.gap))
        .padding(move || style.with(|style| style.padding))
        .min_width(move || Length::Px(style.with(|style| style.min_width)))
        .min_height(move || {
            Length::Px(style.with(|style| {
                if multiline {
                    style.multiline_height
                } else {
                    style.min_height
                }
            }))
        })
        .text_style(move || style.with(|style| style.text_style.clone()))
        .color(move || style.with(|style| *style.text.resolve(state.get())))
        .background(move || style.with(|style| *style.background.resolve(state.get())))
        .border(move || {
            let (focused, invalid) = (focused.get(), invalid.get());
            let mut current = state.get();
            current.focused = focused;
            // Focus shows over hover.
            if focused {
                current.hovered = false;
            }
            style.with(|style| {
                if current.disabled {
                    Border::new(style.border_width, *style.border.resolve(current))
                } else if invalid {
                    Border::new(style.strong_border_width, style.invalid_border)
                } else {
                    let width = if focused {
                        style.strong_border_width
                    } else {
                        style.border_width
                    };
                    Border::new(width, *style.border.resolve(current))
                }
            })
        })
        .corner_radius(move || Corners::all(style.with(|style| style.radius)))
        .cursor(move || {
            if state.is_disabled() {
                CursorIcon::Default
            } else {
                CursorIcon::Text
            }
        })
}

/// Vitral's text field.
pub fn text_field(parts: TextFieldParts) -> Element {
    frame(parts, style_memo(FieldStyle::from_theme))
}

/// Vitral's text field with a style of your own for each theme.
pub fn text_field_with(
    style: impl Fn(&Theme) -> FieldStyle + Clone + 'static,
) -> impl Skin<TextFieldParts> {
    move |parts| frame(parts, style_memo(style.clone()))
}

fn draw_number(parts: NumberFieldParts, style: Style) -> Element {
    let NumberFieldParts {
        mut field,
        increment,
        decrement,
    } = parts;
    let theme = use_theme();
    // An arrow head pointing up or down, in a target of its own.
    let arrow = move |up: bool| {
        let (tip, base) = if up { (0.3, 0.7) } else { (0.7, 0.3) };
        container(
            stroke([
                Point::new(0.15, base),
                Point::new(0.5, tip),
                Point::new(0.85, base),
            ])
            .size(Length::Px(10.0), Length::Px(8.0))
            .stroke_width(1.5),
        )
        .center()
        .width(Length::Px(20.0))
        .grow(1.0)
        .color(move || theme.with(|theme| theme.colors.muted_text))
        .cursor(CursorIcon::Pointer)
    };
    // The field itself steps for keyboards and screen readers.
    let steppers = column((
        arrow(true).element_ref(increment),
        arrow(false).element_ref(decrement),
    ))
    .align_self(Align::Stretch)
    .semantics_hidden();
    field.trailing.push(steppers);
    frame(field, style)
}

/// Vitral's number field.
pub fn number_field(parts: NumberFieldParts) -> Element {
    draw_number(parts, style_memo(FieldStyle::from_theme))
}

/// Vitral's number field with a style of your own for each theme.
pub fn number_field_with(
    style: impl Fn(&Theme) -> FieldStyle + Clone + 'static,
) -> impl Skin<NumberFieldParts> {
    move |parts| draw_number(parts, style_memo(style.clone()))
}

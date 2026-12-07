//! Vitral's buttons.

use super::style::{HOVER_MIX, PRESSED_MIX, control_height, focus_ring, mix};
use crate::{
    button::{ButtonParts, Emphasis},
    look::Skin,
};
use vitral_core::{Border, Color, Corners, Edges, Shadow};
use vitral_layout::{Align, Length};
use vitral_reactive::memo;
use vitral_text::TextStyle;
use vitral_theme::{StateStyle, Theme, Variant, readable_on};
use vitral_view::{CursorIcon, Element, row, use_theme};

/// How a button appears in each state.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonStyle {
    pub background: StateStyle<Color>,
    pub text: StateStyle<Color>,
    pub border: StateStyle<Color>,
    pub shadow: StateStyle<Option<Shadow>>,
    pub border_width: f32,
    pub radius: f32,
    pub padding: Edges,
    pub min_height: f32,
    /// The space between the parts of the content, such as an icon and a text.
    pub gap: f32,
    pub text_style: TextStyle,
}

impl ButtonStyle {
    pub fn from_theme(theme: &Theme, emphasis: Emphasis) -> Self {
        let colors = &theme.colors;
        let clear = Color::TRANSPARENT;
        let (fill, text, border) = match emphasis {
            Emphasis::Normal => (colors.raised_surface, colors.text, colors.control_border),
            Emphasis::Primary => (colors.accent, colors.accent_text, colors.accent),
            Emphasis::Danger => (colors.danger, colors.danger_text, colors.danger),
            Emphasis::Subtle => (clear, colors.text, clear),
        };
        let shade = |amount: f32| match emphasis {
            Emphasis::Subtle => colors.text.with_alpha(amount),
            // Toward the text color: darker in light modes, lighter in dark ones.
            Emphasis::Normal => mix(fill, colors.text, amount),
            // Away from the text on the fill, so it only gets easier to read.
            Emphasis::Primary | Emphasis::Danger => mix(fill, readable_on(text), amount),
        };
        let (disabled_fill, disabled_border) = if emphasis == Emphasis::Subtle {
            (clear, clear)
        } else {
            (colors.disabled_surface, colors.disabled_border)
        };
        let shadow = match (theme.variant, emphasis) {
            (Variant::Balanced | Variant::Glass, Emphasis::Normal | Emphasis::Primary)
                if !theme.mode.is_high_contrast() =>
            {
                let subtle = theme.elevation.shadow(1);
                StateStyle::new(subtle).pressed(None).disabled(None)
            }
            _ => StateStyle::new(None),
        };
        ButtonStyle {
            background: StateStyle::new(fill)
                .hovered(shade(HOVER_MIX))
                .pressed(shade(PRESSED_MIX))
                .disabled(disabled_fill),
            text: StateStyle::new(text).disabled(colors.disabled_text),
            border: StateStyle::new(border).disabled(disabled_border),
            shadow,
            border_width: theme.shape.border_width,
            radius: theme.shape.radii.medium,
            padding: Edges::symmetric(theme.spacing.step(1), theme.spacing.step(3)),
            min_height: control_height(theme),
            gap: theme.spacing.step(2),
            text_style: theme.typography.label.clone(),
        }
    }
}

/// Vitral's button.
pub fn button(parts: ButtonParts) -> Element {
    draw(parts, ButtonStyle::from_theme)
}

/// Vitral's button with a style of your own for each theme and emphasis.
pub fn button_with(
    style: impl Fn(&Theme, Emphasis) -> ButtonStyle + Clone + 'static,
) -> impl Skin<ButtonParts> {
    move |parts: ButtonParts| draw(parts, style.clone())
}

fn draw(parts: ButtonParts, style: impl Fn(&Theme, Emphasis) -> ButtonStyle + 'static) -> Element {
    let ButtonParts {
        content,
        state,
        emphasis,
    } = parts;
    let theme = use_theme();
    let style = memo(move || theme.with(|theme| style(theme, emphasis)));
    let element = row(content)
        .align_items(Align::Center)
        .justify(vitral_layout::Justify::Center)
        .padding(move || style.with(|style| style.padding))
        .gap(move || style.with(|style| style.gap))
        .min_height(move || Length::Px(style.with(|style| style.min_height)))
        .text_style(move || style.with(|style| style.text_style.clone()))
        .background(move || style.with(|style| *style.background.resolve(state.get())))
        .color(move || style.with(|style| *style.text.resolve(state.get())))
        .border(move || {
            style.with(|style| Border::new(style.border_width, *style.border.resolve(state.get())))
        })
        .shadow(move || style.with(|style| *style.shadow.resolve(state.get())))
        .corner_radius(move || Corners::all(style.with(|style| style.radius)))
        .cursor(move || {
            if state.is_disabled() {
                CursorIcon::Default
            } else {
                CursorIcon::Pointer
            }
        });
    focus_ring(element, theme, state)
}

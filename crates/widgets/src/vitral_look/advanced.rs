//! Vitral's skins for grids, trees, tabs and splitters.

use super::style::{HOVER_MIX, mix};
use crate::{advanced::AdvancedItemParts, look::Skin};
use vitral_core::{Border, Color, Corners, Edges, Outline};
use vitral_layout::Length;
use vitral_reactive::{Memo, memo};
use vitral_theme::{Theme, Variant};
use vitral_view::{CursorIcon, Element, column, container, empty, use_theme};

/// How an item in a grid or tree appears.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemStyle {
    pub padding: Edges,
    pub radius: f32,
    pub selected_background: Color,
    pub selected_text: Option<Color>,
    pub focus_ring: Color,
    pub focus_ring_width: f32,
}

impl ItemStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            padding: Edges::symmetric(3.0, 6.0),
            radius: match theme.variant {
                Variant::Neutral => 0.0,
                Variant::Balanced | Variant::Glass => theme.shape.radii.small,
            },
            selected_background: theme.colors.selection,
            selected_text: None,
            focus_ring: theme.colors.focus_ring,
            focus_ring_width: theme.shape.border_width.max(1.0),
        }
    }
}

fn style_memo<S: Clone + PartialEq + 'static>(style: impl Fn(&Theme) -> S + 'static) -> Memo<S> {
    let theme = use_theme();
    memo(move || theme.with(|theme| style(theme)))
}

fn draw_item(parts: AdvancedItemParts, style: Memo<ItemStyle>) -> Element {
    let theme = use_theme();
    let focus = parts.focus;
    let selected: std::rc::Rc<dyn Fn() -> bool> = parts.selected.into();
    let fill = selected.clone();
    let text_sel = selected.clone();
    let border_sel = selected;
    parts
        .content
        .padding(move || style.with(|style| style.padding))
        .corner_radius(move || Corners::all(style.with(|style| style.radius)))
        .color(move || {
            if text_sel()
                && let Some(color) = style.with(|style| style.selected_text)
            {
                color
            } else {
                theme.with(|theme| theme.colors.text)
            }
        })
        .background(move || {
            if fill() {
                style.with(|style| style.selected_background)
            } else {
                Color::TRANSPARENT
            }
        })
        .border(move || {
            style.with(|style| {
                let color = if focus.is_focus_visible() && border_sel() {
                    style.focus_ring
                } else {
                    Color::TRANSPARENT
                };
                Border::new(style.focus_ring_width, color)
            })
        })
}

/// Vitral's grid cell.
pub fn grid_cell(parts: AdvancedItemParts) -> Element {
    draw_item(parts, style_memo(ItemStyle::from_theme))
}

/// Vitral's grid cell with a style of your own for each theme.
pub fn grid_cell_with(
    style: impl Fn(&Theme) -> ItemStyle + Clone + 'static,
) -> impl Skin<AdvancedItemParts> {
    move |parts| draw_item(parts, style_memo(style.clone()))
}

/// Vitral's tree item.
pub fn tree_item(parts: AdvancedItemParts) -> Element {
    draw_item(parts, style_memo(ItemStyle::from_theme))
}

/// Vitral's tree item with a style of your own for each theme.
pub fn tree_item_with(
    style: impl Fn(&Theme) -> ItemStyle + Clone + 'static,
) -> impl Skin<AdvancedItemParts> {
    move |parts| draw_item(parts, style_memo(style.clone()))
}

/// How a tab header appears.
#[derive(Clone, Debug, PartialEq)]
pub struct TabStyle {
    pub padding: Edges,
    pub radius: f32,
    pub background: Color,
    pub selected_background: Color,
    pub text: Color,
    pub selected_text: Color,
    pub border: Color,
    pub selected_border: Color,
    pub border_width: f32,
    /// Optional accent bar drawn at the top or bottom edge of the active tab.
    pub indicator: Option<Color>,
    pub indicator_top: bool,
    pub indicator_thickness: f32,
    pub focus_ring: Color,
    pub focus_ring_width: f32,
}

impl TabStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let colors = &theme.colors;
        let (radius, selected_background, selected_border, indicator) = match theme.variant {
            Variant::Neutral => (0.0, colors.selection, Color::TRANSPARENT, None),
            Variant::Balanced => (
                theme.shape.radii.small,
                colors.raised_surface,
                colors.border,
                Some(colors.accent),
            ),
            Variant::Glass => (
                theme.shape.radii.medium,
                mix(colors.raised_surface, colors.accent, HOVER_MIX),
                colors.border,
                Some(colors.accent),
            ),
        };
        Self {
            padding: Edges::symmetric(5.0, 10.0),
            radius,
            background: Color::TRANSPARENT,
            selected_background,
            text: colors.muted_text,
            selected_text: colors.text,
            border: Color::TRANSPARENT,
            selected_border,
            border_width: theme.shape.border_width,
            indicator,
            indicator_top: false,
            indicator_thickness: 2.0,
            focus_ring: colors.focus_ring,
            focus_ring_width: theme.shape.focus_ring_width,
        }
    }
}

fn draw_tab(parts: AdvancedItemParts, style: Memo<TabStyle>) -> Element {
    let focus = parts.focus;
    let selected: std::rc::Rc<dyn Fn() -> bool> = parts.selected.into();
    let sel_bg = selected.clone();
    let sel_fg = selected.clone();
    let sel_border = selected.clone();
    let sel_top = selected.clone();
    let sel_bottom = selected.clone();

    let bar = move |is_top: bool, is_selected: std::rc::Rc<dyn Fn() -> bool>| {
        empty()
            .height(move || {
                Length::Px(style.with(|style| {
                    if style.indicator.is_some() && style.indicator_top == is_top {
                        style.indicator_thickness
                    } else {
                        0.0
                    }
                }))
            })
            .background(move || {
                style.with(|style| {
                    if is_selected() && style.indicator_top == is_top {
                        style.indicator.unwrap_or(Color::TRANSPARENT)
                    } else {
                        Color::TRANSPARENT
                    }
                })
            })
    };

    let body = container(parts.content)
        .padding(move || style.with(|style| style.padding))
        .color(move || {
            style.with(|style| {
                if sel_fg() {
                    style.selected_text
                } else {
                    style.text
                }
            })
        });

    column((bar(true, sel_top), body, bar(false, sel_bottom)))
        .clip()
        .corner_radius(move || Corners::all(style.with(|style| style.radius)))
        .background(move || {
            style.with(|style| {
                if sel_bg() {
                    style.selected_background
                } else {
                    style.background
                }
            })
        })
        .border(move || {
            style.with(|style| {
                let color = if sel_border() {
                    style.selected_border
                } else {
                    style.border
                };
                Border::new(style.border_width, color)
            })
        })
        .outline(move || {
            (focus.is_focus_visible() && selected()).then(|| {
                style.with(|style| {
                    Outline::new(
                        style.focus_ring_width,
                        -style.focus_ring_width,
                        style.focus_ring,
                    )
                })
            })
        })
        .cursor(CursorIcon::Pointer)
}

/// Vitral's tab header.
pub fn tab(parts: AdvancedItemParts) -> Element {
    draw_tab(parts, style_memo(TabStyle::from_theme))
}

/// Vitral's tab header with a style of your own for each theme.
pub fn tab_with(
    style: impl Fn(&Theme) -> TabStyle + Clone + 'static,
) -> impl Skin<AdvancedItemParts> {
    move |parts| draw_tab(parts, style_memo(style.clone()))
}

/// How a split-pane divider appears.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitterStyle {
    pub rest: Color,
    pub focused: Color,
}

impl SplitterStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        Self {
            rest: theme.colors.border,
            focused: theme.colors.focus_ring,
        }
    }
}

fn draw_splitter(parts: AdvancedItemParts, style: Memo<SplitterStyle>) -> Element {
    let focus = parts.focus;
    parts.content.background(move || {
        style.with(|style| {
            if focus.is_focus_visible() {
                style.focused
            } else {
                style.rest
            }
        })
    })
}

/// Vitral's split-pane divider.
pub fn splitter(parts: AdvancedItemParts) -> Element {
    draw_splitter(parts, style_memo(SplitterStyle::from_theme))
}

/// Vitral's split-pane divider with a style of your own for each theme.
pub fn splitter_with(
    style: impl Fn(&Theme) -> SplitterStyle + Clone + 'static,
) -> impl Skin<AdvancedItemParts> {
    move |parts| draw_splitter(parts, style_memo(style.clone()))
}

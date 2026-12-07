//! Vitral's layers that float over the interface: popovers, menus, dialogs and toasts.

use super::style::{HOVER_MIX, control_height, panel_border};
use crate::{
    dialog::DialogParts,
    look::Skin,
    menu::{MenuItemMark, MenuItemParts, MenuParts, MenuSeparatorParts},
    popover::PopoverParts,
    toast::{ToastKind, ToastParts, ToastStackParts},
};
use vitral_core::{Border, Color, Corners, Edges, Outline, Point, Shadow};
use vitral_layout::{Align, Length};
use vitral_reactive::{Memo, memo};
use vitral_text::TextStyle;
use vitral_theme::{Layer, Material, Theme};
use vitral_view::{
    CursorIcon, Element, OverlayMotion, ScrollAxes, Transition, column, container, empty, row,
    stroke, use_theme,
};

/// How Vitral's layers appear and leave: a short fade with a small slide.
pub fn layer_motion(theme: &Theme) -> OverlayMotion {
    OverlayMotion {
        enter: Transition::eased(theme.motion.fast, theme.motion.enter),
        exit: Transition::eased(theme.motion.fast, theme.motion.exit),
        slide: 4.0,
    }
}

/// The color Vitral draws behind its dialogs.
pub fn scrim(theme: &Theme) -> Color {
    Color::BLACK.with_alpha(if theme.mode.is_dark() { 0.6 } else { 0.4 })
}

/// A floating panel.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelStyle {
    pub material: Material,
    pub text: Color,
    pub border: Color,
    pub border_width: f32,
    pub radius: f32,
    pub padding: Edges,
    pub shadow: Option<Shadow>,
    pub text_style: TextStyle,
}

impl PanelStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        PanelStyle {
            material: theme.materials.get(Layer::Floating),
            text: theme.colors.text,
            border: panel_border(theme),
            border_width: theme.shape.border_width,
            radius: theme.shape.radii.large.min(10.0),
            padding: Edges::all(theme.spacing.step(3)),
            shadow: theme.elevation.shadow(3),
            text_style: theme.typography.body.clone(),
        }
    }
}

fn style_memo<S: Clone + PartialEq + 'static>(style: impl Fn(&Theme) -> S + 'static) -> Memo<S> {
    let theme = use_theme();
    memo(move || theme.with(|theme| style(theme)))
}

/// Paints a panel's surface around `element`.
fn panel<S: Clone + PartialEq + 'static>(
    element: Element,
    style: Memo<S>,
    part: fn(&S) -> &PanelStyle,
) -> Element {
    let read = move |get: fn(&PanelStyle) -> Color| style.with(|style| get(part(style)));
    element
        .padding(move || style.with(|style| part(style).padding))
        .text_style(move || style.with(|style| part(style).text_style.clone()))
        .color(move || read(|panel| panel.text))
        .material(move || style.with(|style| part(style).material))
        .border(move || {
            style.with(|style| {
                let panel = part(style);
                Border::new(panel.border_width, panel.border)
            })
        })
        .corner_radius(move || Corners::all(style.with(|style| part(style).radius)))
        .shadow(move || style.with(|style| part(style).shadow))
}

fn draw_popover(parts: PopoverParts, style: Memo<PanelStyle>) -> Element {
    let content = column(parts.content).scroll(ScrollAxes::Vertical);
    panel(content, style, |style| style).max_width(360.0)
}

/// Vitral's popover.
pub fn popover(parts: PopoverParts) -> Element {
    draw_popover(parts, style_memo(PanelStyle::from_theme))
}

/// Vitral's popover with a style of your own for each theme.
pub fn popover_with(
    style: impl Fn(&Theme) -> PanelStyle + Clone + 'static,
) -> impl Skin<PopoverParts> {
    move |parts| draw_popover(parts, style_memo(style.clone()))
}

/// How a menu and its items appear.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuStyle {
    pub panel: PanelStyle,
    pub min_width: f32,
    pub item_height: f32,
    pub item_padding: Edges,
    pub item_radius: f32,
    /// The background of the item under the pointer or with focus.
    pub highlight: Color,
    /// Optional text and mark color override while an item is highlighted.
    pub highlight_text: Option<Color>,
    pub shortcut: Color,
    pub disabled_text: Color,
    pub mark: Color,
    pub separator: Color,
    pub gap: f32,
    pub focus_ring: Color,
    pub focus_ring_width: f32,
}

impl MenuStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let step = |level| theme.spacing.step(level);
        let mut panel = PanelStyle::from_theme(theme);
        panel.padding = Edges::all(step(1));
        panel.text_style = theme.typography.label.clone();
        MenuStyle {
            // Over the panel, whatever shows through it.
            highlight: theme.colors.text.with_alpha(HOVER_MIX),
            highlight_text: None,
            panel,
            min_width: 180.0,
            item_height: control_height(theme),
            item_padding: Edges::symmetric(step(1), step(2)),
            item_radius: theme.shape.radii.small,
            shortcut: theme.colors.muted_text,
            disabled_text: theme.colors.disabled_text,
            mark: theme.colors.accent,
            separator: theme.colors.border,
            gap: step(2),
            focus_ring: theme.colors.focus_ring,
            focus_ring_width: theme.shape.focus_ring_width,
        }
    }
}

fn draw_menu(parts: MenuParts, style: Memo<MenuStyle>) -> Element {
    let items = parts.items.scroll(ScrollAxes::Vertical);
    panel(items, style, |style| &style.panel)
        .min_width(move || Length::Px(style.with(|style| style.min_width)))
}

/// Vitral's menu.
pub fn menu(parts: MenuParts) -> Element {
    draw_menu(parts, style_memo(MenuStyle::from_theme))
}

/// Vitral's menu with a style of your own for each theme.
pub fn menu_with(style: impl Fn(&Theme) -> MenuStyle + Clone + 'static) -> impl Skin<MenuParts> {
    move |parts| draw_menu(parts, style_memo(style.clone()))
}

fn draw_item(parts: MenuItemParts, style: Memo<MenuStyle>) -> Element {
    let MenuItemParts {
        label,
        shortcut,
        state,
        mark,
        checked,
        open,
    } = parts;
    let points = match mark {
        MenuItemMark::Radio => [
            Point::new(0.5, 0.5),
            Point::new(0.5, 0.5),
            Point::new(0.5, 0.5),
        ],
        _ => [
            Point::new(0.14, 0.52),
            Point::new(0.4, 0.76),
            Point::new(0.86, 0.26),
        ],
    };
    let highlighted = move || {
        let current = state.get();
        !current.disabled && (current.hovered || current.focused || open.get())
    };
    // Room for a mark on every item, so labels line up.
    let leading = stroke(points)
        .size(Length::Px(12.0), Length::Px(12.0))
        .shrink(0.0)
        .stroke_width(move || match (checked.get(), mark) {
            (false, _) => 0.0,
            (true, MenuItemMark::Radio) => 6.0,
            (true, _) => 2.0,
        })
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
    let trailing = match (shortcut, mark) {
        (_, MenuItemMark::Submenu) => stroke([
            Point::new(0.3, 0.15),
            Point::new(0.75, 0.5),
            Point::new(0.3, 0.85),
        ])
        .size(Length::Px(9.0), Length::Px(10.0))
        .shrink(0.0)
        .stroke_width(1.5),
        (Some(shortcut), _) => container(shortcut).shrink(0.0).color(move || {
            let active = highlighted();
            style.with(|style| {
                if state.is_disabled() {
                    style.disabled_text
                } else if active && let Some(fg) = style.highlight_text {
                    fg
                } else {
                    style.shortcut
                }
            })
        }),
        (None, _) => empty(),
    };
    row((leading, container(label).grow(1.0), trailing))
        .align_items(Align::Center)
        .shrink(0.0)
        .gap(move || style.with(|style| style.gap))
        .padding(move || style.with(|style| style.item_padding))
        .min_height(move || Length::Px(style.with(|style| style.item_height)))
        .corner_radius(move || Corners::all(style.with(|style| style.item_radius)))
        .color(move || {
            let disabled = state.is_disabled();
            let active = highlighted();
            style.with(|style| {
                if disabled {
                    style.disabled_text
                } else if active && let Some(fg) = style.highlight_text {
                    fg
                } else {
                    style.panel.text
                }
            })
        })
        .background(move || {
            let active = highlighted();
            style.with(|style| {
                if active {
                    style.highlight
                } else {
                    Color::TRANSPARENT
                }
            })
        })
        // Inside the item, where the menu does not clip it.
        .outline(move || {
            state.is_focus_visible().then(|| {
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

/// Vitral's menu item.
pub fn menu_item(parts: MenuItemParts) -> Element {
    draw_item(parts, style_memo(MenuStyle::from_theme))
}

/// Vitral's menu item with a style of your own for each theme.
pub fn menu_item_with(
    style: impl Fn(&Theme) -> MenuStyle + Clone + 'static,
) -> impl Skin<MenuItemParts> {
    move |parts| draw_item(parts, style_memo(style.clone()))
}

fn draw_separator(style: Memo<MenuStyle>) -> Element {
    column(
        container(())
            .height(1.0)
            .background(move || style.with(|style| style.separator)),
    )
    .shrink(0.0)
    .padding(Edges::symmetric(4.0, 6.0))
}

/// Vitral's menu separator.
pub fn menu_separator(_: MenuSeparatorParts) -> Element {
    draw_separator(style_memo(MenuStyle::from_theme))
}

/// Vitral's menu separator with a style of your own for each theme.
pub fn menu_separator_with(
    style: impl Fn(&Theme) -> MenuStyle + Clone + 'static,
) -> impl Skin<MenuSeparatorParts> {
    move |_| draw_separator(style_memo(style.clone()))
}

/// How a dialog appears.
#[derive(Clone, Debug, PartialEq)]
pub struct DialogStyle {
    pub panel: PanelStyle,
    pub title: TextStyle,
    pub gap: f32,
    pub width: f32,
}

impl DialogStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let mut panel = PanelStyle::from_theme(theme);
        panel.material = theme.materials.get(Layer::Overlay);
        panel.radius = theme.shape.radii.large;
        panel.padding = Edges::all(theme.spacing.step(5));
        panel.shadow = theme.elevation.shadow(4);
        DialogStyle {
            panel,
            title: theme.typography.title.clone(),
            gap: theme.spacing.step(4),
            width: 420.0,
        }
    }
}

fn draw_dialog(parts: DialogParts, style: Memo<DialogStyle>) -> Element {
    let title = container(parts.title).text_style(move || style.with(|style| style.title.clone()));
    let content = column((title, parts.content))
        .gap(move || style.with(|style| style.gap))
        .scroll(ScrollAxes::Vertical);
    panel(content, style, |style| &style.panel)
        .width(move || Length::Px(style.with(|style| style.width)))
}

/// Vitral's dialog.
pub fn dialog(parts: DialogParts) -> Element {
    draw_dialog(parts, style_memo(DialogStyle::from_theme))
}

/// Vitral's dialog with a style of your own for each theme.
pub fn dialog_with(
    style: impl Fn(&Theme) -> DialogStyle + Clone + 'static,
) -> impl Skin<DialogParts> {
    move |parts| draw_dialog(parts, style_memo(style.clone()))
}

/// How a toast appears.
#[derive(Clone, Debug, PartialEq)]
pub struct ToastStyle {
    pub panel: PanelStyle,
    /// The bar that tells the kinds apart.
    pub info: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub gap: f32,
    pub width: f32,
}

impl ToastStyle {
    pub fn from_theme(theme: &Theme) -> Self {
        let mut panel = PanelStyle::from_theme(theme);
        panel.padding = Edges::symmetric(theme.spacing.step(2), theme.spacing.step(3));
        ToastStyle {
            panel,
            info: theme.colors.accent,
            success: theme.colors.success,
            warning: theme.colors.warning,
            error: theme.colors.danger,
            gap: theme.spacing.step(2),
            width: 360.0,
        }
    }

    pub fn bar(&self, kind: ToastKind) -> Color {
        match kind {
            ToastKind::Info => self.info,
            ToastKind::Success => self.success,
            ToastKind::Warning => self.warning,
            ToastKind::Error => self.error,
        }
    }
}

fn draw_toast(parts: ToastParts, style: Memo<ToastStyle>) -> Element {
    let ToastParts {
        message,
        kind,
        action,
        close,
        ..
    } = parts;
    let bar = container(())
        .width(4.0)
        .shrink(0.0)
        .align_self(Align::Stretch)
        .corner_radius(2.0)
        .background(move || style.with(|style| style.bar(kind)));
    let content = row((
        bar,
        container(message).grow(1.0).min_width(Length::Px(0.0)),
        action.unwrap_or_else(empty),
        close.unwrap_or_else(empty),
    ))
    .align_items(Align::Center)
    .gap(move || style.with(|style| style.gap));
    panel(content, style, |style| &style.panel)
        .width(move || Length::Px(style.with(|style| style.width)))
        .shrink(0.0)
}

/// Vitral's toast.
pub fn toast(parts: ToastParts) -> Element {
    draw_toast(parts, style_memo(ToastStyle::from_theme))
}

/// Vitral's toast with a style of your own for each theme.
pub fn toast_with(style: impl Fn(&Theme) -> ToastStyle + Clone + 'static) -> impl Skin<ToastParts> {
    move |parts| draw_toast(parts, style_memo(style.clone()))
}

/// Vitral's stack of toasts.
pub fn toast_stack(parts: ToastStackParts) -> Element {
    let style = style_memo(ToastStyle::from_theme);
    parts.toasts.gap(move || style.with(|style| style.gap))
}

/// Vitral's stack of toasts with a style of your own for each theme.
pub fn toast_stack_with(
    style: impl Fn(&Theme) -> ToastStyle + Clone + 'static,
) -> impl Skin<ToastStackParts> {
    move |parts: ToastStackParts| {
        let style = style_memo(style.clone());
        parts.toasts.gap(move || style.with(|style| style.gap))
    }
}

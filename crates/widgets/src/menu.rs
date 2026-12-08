//! Menus: lists of commands that float over the interface, opened by a button or as a
//! context menu.

use crate::{
    binding::Binding,
    button::{ButtonParts, Emphasis},
    common::{Callback, Common, ControlState},
    look::{Look, SharedSkin, Skin, layer_motion, shared, use_look},
};
use std::{cell::RefCell, rc::Rc};
use vitral_core::Point;
use vitral_reactive::{Memo, Signal, memo, signal, untrack};
use vitral_view::{
    Children, Control, ControlAction, ControlCx, ControlEvent, DismissReason, Element, ElementRef,
    GroupStep, OutsidePress, Overlay, OverlayAlign, Placement, Propagation, Role, SemanticAction,
    Semantics, Side, Toggled, View, column, container, text,
};

type Handler = Rc<Callback<()>>;

#[derive(Clone)]
enum ItemKind {
    Command,
    Check(Binding<bool>),
    Radio {
        chosen: Rc<dyn Fn() -> bool>,
        choose: Rc<dyn Fn()>,
    },
    Submenu(Rc<dyn Fn() -> Menu>),
}

/// One command of a [`Menu`].
#[must_use = "an item does nothing until it is part of a menu"]
pub struct MenuItem {
    label: String,
    shortcut: Option<String>,
    disabled: bool,
    kind: ItemKind,
    on_select: Option<Box<dyn FnMut(())>>,
}

impl MenuItem {
    fn with_kind(label: impl Into<String>, kind: ItemKind) -> Self {
        Self {
            label: label.into(),
            shortcut: None,
            disabled: false,
            kind,
            on_select: None,
        }
    }

    /// A command. Choosing it closes the menu and runs [`MenuItem::on_select`].
    pub fn new(label: impl Into<String>) -> Self {
        Self::with_kind(label, ItemKind::Command)
    }

    /// A command that turns `checked` on and off, showing which it is.
    pub fn checkbox(label: impl Into<String>, checked: impl Into<Binding<bool>>) -> Self {
        Self::with_kind(label, ItemKind::Check(checked.into()))
    }

    /// One of the choices of `selected`: chosen while it equals `value`, which choosing it
    /// stores.
    pub fn radio<T: Clone + PartialEq + 'static>(
        label: impl Into<String>,
        selected: impl Into<Binding<T>>,
        value: T,
    ) -> Self {
        let selected = selected.into();
        let chosen = {
            let (selected, value) = (selected.clone(), value.clone());
            Rc::new(move || selected.get() == value)
        };
        let choose = Rc::new(move || selected.set(value.clone()));
        Self::with_kind(label, ItemKind::Radio { chosen, choose })
    }

    /// A command that opens another menu beside this one.
    pub fn submenu(label: impl Into<String>, menu: impl Fn() -> Menu + 'static) -> Self {
        Self::with_kind(label, ItemKind::Submenu(Rc::new(menu)))
    }

    /// Shows the keys that do the same, written by the application. The menu does not bind
    /// them; use [`Element::bind`](vitral_view::Element::bind) or a keymap.
    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// Shows the item without letting it be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs after the item is chosen and the menu closed.
    pub fn on_select(mut self, mut handler: impl FnMut() + 'static) -> Self {
        self.on_select = Some(Box::new(move |()| handler()));
        self
    }
}

enum Entry {
    Item(Box<MenuItem>),
    Separator,
}

/// The commands of a menu, built each time it opens.
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::{Menu, MenuItem};
///
/// let grid = signal(true);
/// let zoom = signal(100_u32);
/// let menu = Menu::new()
///     .item(MenuItem::new("Export").shortcut("Ctrl+E").on_select(|| {}))
///     .separator()
///     .item(MenuItem::checkbox("Show grid", grid))
///     .item(MenuItem::submenu("Zoom", move || {
///         Menu::new()
///             .item(MenuItem::radio("100%", zoom, 100))
///             .item(MenuItem::radio("200%", zoom, 200))
///     }));
/// ```
#[derive(Default)]
#[must_use = "a menu does nothing until something opens it"]
pub struct Menu {
    entries: Vec<Entry>,
}

impl Menu {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn item(mut self, item: MenuItem) -> Self {
        self.entries.push(Entry::Item(Box::new(item)));
        self
    }

    pub fn items(self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        items.into_iter().fold(self, Menu::item)
    }

    /// A line between groups of items.
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }
}

/// What the skin of a menu draws: the panel around its items.
pub struct MenuParts {
    /// The items, already arranged one under another.
    pub items: Element,
}

/// What an item of a menu does, for its skin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItemMark {
    Command,
    Check,
    Radio,
    Submenu,
}

/// What the skin of a menu item draws.
pub struct MenuItemParts {
    pub label: Element,
    /// The keys that do the same, as written by the application.
    pub shortcut: Option<Element>,
    pub state: ControlState,
    pub mark: MenuItemMark,
    /// Whether a check or radio item is on; always false for others.
    pub checked: Memo<bool>,
    /// Whether a submenu's menu is open.
    pub open: Memo<bool>,
}

/// What the skin of a separator draws.
pub struct MenuSeparatorParts {}

/// How menus are drawn.
#[derive(Clone)]
struct Skins {
    look: Look,
}

/// One open menu and what is under it.
struct Level {
    /// The open signals of the submenus, by position among the items.
    submenus: RefCell<Vec<(usize, Signal<bool>)>>,
    items: RefCell<Vec<Item>>,
}

struct Item {
    element: ElementRef,
    label: String,
    disabled: bool,
}

impl Level {
    /// Closes every submenu of this menu but the one at `keep`.
    fn close_submenus(&self, keep: Option<usize>) {
        for (index, open) in self.submenus.borrow().clone() {
            if Some(index) != keep && open.is_alive() && open.get_untracked() {
                open.set(false);
            }
        }
    }

    /// The next enabled item after `current` that starts with what was typed.
    fn search(&self, typed: &str, current: usize) -> Option<ElementRef> {
        let typed = typed.to_lowercase();
        let items = self.items.borrow();
        let count = items.len();
        (1..=count)
            .map(|step| (current + step) % count)
            .find(|&index| {
                let item = &items[index];
                !item.disabled && item.label.to_lowercase().starts_with(&typed)
            })
            .map(|index| items[index].element)
    }
}

/// Where a submenu hangs from.
#[derive(Clone, Copy)]
struct Parent {
    element: ElementRef,
    open: Signal<bool>,
}

/// The behavior of one item.
struct ItemBehavior {
    level: Rc<Level>,
    /// Its position among the items of its menu.
    index: usize,
    kind: ItemKind,
    element: ElementRef,
    /// Closes the whole menu.
    close: Rc<dyn Fn()>,
    on_select: Handler,
    /// For a submenu: whether it is open, and its first item.
    submenu: Option<(Signal<bool>, ElementRef)>,
    parent: Option<Parent>,
}

impl ItemBehavior {
    fn choose(&self) {
        match &self.kind {
            ItemKind::Submenu(_) => return,
            ItemKind::Command => {}
            ItemKind::Check(checked) => {
                let next = !untrack(|| checked.get());
                checked.set(next);
            }
            ItemKind::Radio { choose, .. } => choose(),
        }
        let on_select = self.on_select.clone();
        (self.close)();
        // Last: the application may remove the menu's owner.
        on_select.call(());
    }

    fn open_submenu(&self) -> Option<ElementRef> {
        let (open, first) = self.submenu?;
        self.level.close_submenus(Some(self.index));
        open.set(true);
        Some(first)
    }
}

impl Control for ItemBehavior {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(_) => {}
            ControlEvent::PointerEnter => {
                cx.focus_element(self.element, false);
                match self.submenu {
                    Some(_) => {
                        self.open_submenu();
                    }
                    None => self.level.close_submenus(None),
                }
                return Propagation::Continue;
            }
            ControlEvent::GroupFocus => self.level.close_submenus(None),
            ControlEvent::Click => {
                if self.open_submenu().is_none() {
                    self.choose();
                }
            }
            ControlEvent::Command { action, .. } if cx.is_target() => {
                let step = match action {
                    ControlAction::Press | ControlAction::Confirm => {
                        match self.open_submenu() {
                            Some(first) => cx.focus_element(first, true),
                            None => self.choose(),
                        }
                        return Propagation::Stop;
                    }
                    ControlAction::Right => match self.open_submenu() {
                        Some(first) => {
                            cx.focus_element(first, true);
                            return Propagation::Stop;
                        }
                        None => return Propagation::Continue,
                    },
                    ControlAction::Left => {
                        let Some(parent) = self.parent else {
                            return Propagation::Continue;
                        };
                        cx.focus_element(parent.element, true);
                        parent.open.set(false);
                        return Propagation::Stop;
                    }
                    ControlAction::Up => GroupStep::Previous,
                    ControlAction::Down => GroupStep::Next,
                    ControlAction::Home | ControlAction::PageUp => GroupStep::First,
                    ControlAction::End | ControlAction::PageDown => GroupStep::Last,
                    // Escape goes on, closing the menu on top.
                    _ => return Propagation::Continue,
                };
                cx.focus_in_group(step);
            }
            ControlEvent::Text(typed) if cx.is_target() => {
                match self.level.search(typed, self.index) {
                    Some(element) => {
                        cx.focus_element(element, true);
                        self.level.close_submenus(None);
                    }
                    None => return Propagation::Continue,
                }
            }
            ControlEvent::Assistive(action) => match action {
                SemanticAction::Expand if self.submenu.is_some() => {
                    self.open_submenu();
                }
                SemanticAction::Collapse if self.submenu.is_some() => {
                    self.level.close_submenus(None);
                }
                _ => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn is_clickable(&self) -> bool {
        true
    }
}

/// One item of an open menu.
#[allow(clippy::too_many_arguments)]
fn item_element(
    item: MenuItem,
    index: usize,
    element: ElementRef,
    level: &Rc<Level>,
    close: &Rc<dyn Fn()>,
    parent: Option<Parent>,
    skins: &Skins,
) -> Element {
    let state = ControlState::new();
    let mark = match item.kind {
        ItemKind::Command => MenuItemMark::Command,
        ItemKind::Check(_) => MenuItemMark::Check,
        ItemKind::Radio { .. } => MenuItemMark::Radio,
        ItemKind::Submenu(_) => MenuItemMark::Submenu,
    };
    let checked = match item.kind.clone() {
        ItemKind::Check(binding) => memo(move || binding.get()),
        ItemKind::Radio { chosen, .. } => memo(move || chosen()),
        _ => memo(|| false),
    };
    let submenu =
        matches!(item.kind, ItemKind::Submenu(_)).then(|| (signal(false), ElementRef::new()));
    if let Some((open, _)) = submenu {
        level.submenus.borrow_mut().push((index, open));
    }
    let open = memo(move || submenu.is_some_and(|(open, _)| open.get()));
    let role = match mark {
        MenuItemMark::Check => Role::MenuItemCheckBox,
        MenuItemMark::Radio => Role::MenuItemRadio,
        _ => Role::MenuItem,
    };
    let mut semantics = Semantics::new(role).label(item.label.clone());
    if matches!(mark, MenuItemMark::Check | MenuItemMark::Radio) {
        semantics = semantics.toggled(move || {
            if checked.get() {
                Toggled::On
            } else {
                Toggled::Off
            }
        });
    }
    if submenu.is_some() {
        semantics = semantics.expanded(move || open.get());
    }
    if let Some(shortcut) = &item.shortcut {
        semantics = semantics.shortcut(shortcut.clone());
    }
    let built = skins.look.menu_item.build(MenuItemParts {
        label: text(item.label.clone()),
        shortcut: item
            .shortcut
            .clone()
            .map(|shortcut| text(shortcut).semantics_hidden()),
        state,
        mark,
        checked,
        open,
    });
    let overlay = submenu.map(|(open, first)| {
        let ItemKind::Submenu(build) = item.kind.clone() else {
            unreachable!("only submenus have a submenu");
        };
        let (close, skins) = (close.clone(), skins.clone());
        let on_tab = close.clone();
        let motion_look = skins.look.clone();
        let overlay = Overlay::new(open, move || {
            let menu = build();
            menu_element(
                menu,
                &close,
                Some(Parent { element, open }),
                first,
                element,
                &skins,
            )
        })
        .placement(Placement::new(Side::Right, OverlayAlign::Start).offset(0.0))
        // A press elsewhere goes on to close the menus around it.
        .outside_press(OutsidePress::PassThrough)
        .on_dismiss(move |reason| {
            if reason == DismissReason::Tab {
                on_tab();
            }
        });
        layer_motion(overlay, &motion_look)
    });
    let built = built
        .control(ItemBehavior {
            level: level.clone(),
            index,
            kind: item.kind.clone(),
            element,
            close: close.clone(),
            on_select: Callback::new(item.on_select),
            submenu,
            parent,
        })
        .focusable()
        .element_ref(element)
        .interaction(state.interaction)
        .disabled(item.disabled)
        .semantics(semantics);
    match overlay {
        Some(overlay) => built.overlay(overlay),
        None => built,
    }
}

/// An open menu. `first` is given to its first item that can be chosen, and `named_by` is
/// what opened it.
fn menu_element(
    menu: Menu,
    close: &Rc<dyn Fn()>,
    parent: Option<Parent>,
    first: ElementRef,
    named_by: ElementRef,
    skins: &Skins,
) -> Element {
    untrack(|| {
        let level = Rc::new(Level {
            submenus: RefCell::default(),
            items: RefCell::default(),
        });
        let enabled = |entry: &Entry| matches!(entry, Entry::Item(item) if !item.disabled);
        let start = menu.entries.iter().position(enabled);
        let mut rows = Vec::new();
        let mut index = 0;
        for (position, entry) in menu.entries.into_iter().enumerate() {
            match entry {
                Entry::Separator => rows.push(
                    skins
                        .look
                        .menu_separator
                        .build(MenuSeparatorParts {})
                        .semantics(Semantics::new(Role::Separator)),
                ),
                Entry::Item(item) => {
                    let element = if Some(position) == start {
                        first
                    } else {
                        ElementRef::new()
                    };
                    level.items.borrow_mut().push(Item {
                        element,
                        label: item.label.clone(),
                        disabled: item.disabled,
                    });
                    rows.push(item_element(
                        *item, index, element, &level, close, parent, skins,
                    ));
                    index += 1;
                }
            }
        }
        skins
            .look
            .menu
            .build(MenuParts {
                items: column(rows).focus_group(),
            })
            // Takes focus itself when nothing in it can.
            .focusable()
            .tab_stop(false)
            .semantics(Semantics::new(Role::Menu).labelled_by(named_by))
    })
}

/// The overlay of a whole menu, shown while `open`.
fn root_overlay(
    open: Signal<bool>,
    menu: Rc<dyn Fn() -> Menu>,
    named_by: ElementRef,
    look: Look,
) -> Overlay {
    let first = ElementRef::new();
    let close: Rc<dyn Fn()> = Rc::new(move || {
        if open.is_alive() {
            open.set(false);
        }
    });
    let skins = Skins { look: look.clone() };
    let overlay = Overlay::new(open, move || {
        let items = untrack(|| menu());
        menu_element(items, &close, None, first, named_by, &skins)
    })
    .initial_focus(first)
    .focus_first();
    layer_motion(overlay, &look)
}

/// A button showing `content` that opens the menu `menu` returns. A click, Space, Enter or
/// the down arrow opens it. In the menu, the arrows, Home, End and typing move, Enter,
/// Space or a click choose, the right and left arrows open and leave submenus, and Escape,
/// Tab or a press outside close it.
///
/// ```
/// use vitral_widgets::{Menu, MenuItem, menu_button};
///
/// let file = menu_button("File", || {
///     Menu::new().item(MenuItem::new("New").on_select(|| {}))
/// });
/// ```
pub fn menu_button(content: impl Children, menu: impl Fn() -> Menu + 'static) -> MenuButton {
    MenuButton {
        content: content.into_children(),
        menu: Rc::new(menu),
        emphasis: Emphasis::default(),
        placement: Placement::default(),
        skin: None,
        common: Common::default(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct MenuButton {
    content: Vec<Element>,
    menu: Rc<dyn Fn() -> Menu>,
    emphasis: Emphasis,
    placement: Placement,
    skin: Option<SharedSkin<ButtonParts>>,
    common: Common,
}

impl MenuButton {
    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    /// Where the menu opens; below the button by default.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Draws this button with `skin` instead of the look's.
    pub fn skin(mut self, skin: impl Skin<ButtonParts>) -> Self {
        self.skin = Some(shared(skin));
        self
    }

    common_methods!();
}

struct MenuButtonBehavior {
    open: Signal<bool>,
    activation: crate::button::Activation,
}

impl Control for MenuButtonBehavior {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        let open = self.open;
        match event {
            ControlEvent::Command {
                action: ControlAction::Down | ControlAction::Open,
                ..
            } if cx.is_target() => {
                open.set(true);
                return Propagation::Stop;
            }
            ControlEvent::Assistive(SemanticAction::Expand) => {
                open.set(true);
                return Propagation::Stop;
            }
            ControlEvent::Assistive(SemanticAction::Collapse) => {
                open.set(false);
                return Propagation::Stop;
            }
            _ => {}
        }
        match self.activation.handle(cx, event, true) {
            Some(activated) => {
                if activated {
                    open.set(!open.get_untracked());
                }
                Propagation::Stop
            }
            None => Propagation::Continue,
        }
    }

    fn is_clickable(&self) -> bool {
        true
    }
}

impl View for MenuButton {
    fn into_element(self) -> Element {
        untrack(move || {
            let mut common = self.common;
            let state = ControlState::new();
            let focus = common.focus.take().unwrap_or_default();
            let open = signal(false);
            let look = use_look();
            let skin = self.skin.unwrap_or_else(|| look.button.clone());
            let trigger = ElementRef::new();
            let element = skin.build(ButtonParts {
                content: self.content,
                state,
                emphasis: self.emphasis,
            });
            let overlay = root_overlay(open, self.menu, trigger, look).placement(self.placement);
            let mut semantics = Semantics::new(Role::Button).expanded(move || open.get());
            if let Some(labelled_by) = common.labelled_by {
                semantics = semantics.labelled_by(labelled_by);
            }
            let element = element
                .control(MenuButtonBehavior {
                    open,
                    activation: Default::default(),
                })
                .focus(focus)
                .element_ref(trigger)
                .interaction(state.interaction)
                .semantics(semantics)
                .overlay(overlay);
            common.apply(element)
        })
    }
}

/// Wraps `content` so that asking for a context menu on it, with the right button, the
/// Menu key or Shift+F10, opens the menu `menu` returns where it was asked for.
///
/// ```
/// use vitral_view::text;
/// use vitral_widgets::{Menu, MenuItem, context_menu};
///
/// let photo = context_menu(text("Photo"), || {
///     Menu::new().item(MenuItem::new("Rotate").on_select(|| {}))
/// });
/// ```
pub fn context_menu(content: impl View, menu: impl Fn() -> Menu + 'static) -> Element {
    let content = content.into_element();
    untrack(move || {
        let open = signal(false);
        let at = signal(Point::default());
        menu_popup(open, content, menu)
            .at_point(move || at.get_untracked())
            .into_element()
            .on_context_menu(move |point| {
                at.set(point);
                open.set(true);
            })
    })
}

/// Shows the menu `menu` returns beside `anchor` while `open` is true. The application
/// sets `open`, for instance after finding what is under the pointer in a canvas it draws
/// itself; the menu sets it back to false when it closes, after a choice, Escape, Tab or a
/// press outside. The menu is built each time it opens and works from the keyboard like
/// any other menu.
///
/// ```
/// use vitral_core::Point;
/// use vitral_reactive::signal;
/// use vitral_view::text;
/// use vitral_widgets::{Menu, MenuItem, menu_popup};
///
/// let open = signal(false);
/// let at = signal(Point::new(120.0, 80.0));
/// let map = menu_popup(open, text("Map"), || {
///     Menu::new().item(MenuItem::new("Drop a pin").on_select(|| {}))
/// })
/// .at_point(move || at.get());
/// ```
pub fn menu_popup(
    open: Signal<bool>,
    anchor: impl View,
    menu: impl Fn() -> Menu + 'static,
) -> MenuPopup {
    MenuPopup {
        open,
        anchor: anchor.into_element(),
        menu: Rc::new(menu),
        placement: Placement::default(),
        point: None,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct MenuPopup {
    open: Signal<bool>,
    anchor: Element,
    menu: Rc<dyn Fn() -> Menu>,
    placement: Placement,
    point: Option<Rc<dyn Fn() -> Point>>,
}

impl MenuPopup {
    /// Where the menu opens beside the anchor; below it by default.
    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// Opens the menu next to the point `point` returns, in window coordinates, instead of
    /// beside the anchor. It is read again at each layout.
    pub fn at_point(mut self, point: impl Fn() -> Point + 'static) -> Self {
        self.point = Some(Rc::new(point));
        self
    }
}

impl View for MenuPopup {
    fn into_element(self) -> Element {
        untrack(move || {
            let area = ElementRef::new();
            let overlay = root_overlay(self.open, self.menu, area, use_look());
            let overlay = match self.point {
                Some(point) => overlay.at_point(move || point()),
                None => overlay.placement(self.placement),
            };
            container(self.anchor).element_ref(area).overlay(overlay)
        })
    }
}

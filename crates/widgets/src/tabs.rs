//! Tabs with application-owned active selection and lazy panels.

use crate::{Binding, advanced::item, look::use_look};
use std::{cell::RefCell, rc::Rc};
use vitral_reactive::memo;
use vitral_view::{
    CursorIcon, Element, ElementRef, FocusHandle, Key, NamedKey, Propagation, Role, Semantics,
    View, column, container, dynamic, empty, row, text,
};

type HeaderChange = Box<dyn FnOnce(Element) -> Element>;

/// One tab: its label and the panel it shows.
pub struct Tab {
    label: String,
    panel: Rc<dyn Fn() -> Element>,
    header: RefCell<Option<HeaderChange>>,
    close: Option<(String, Rc<dyn Fn()>)>,
    focus: Option<FocusHandle>,
}

impl Tab {
    pub fn new<V: View>(label: impl Into<String>, panel: impl Fn() -> V + 'static) -> Self {
        Self {
            label: label.into(),
            panel: Rc::new(move || panel().into_element()),
            header: RefCell::new(None),
            close: None,
            focus: None,
        }
    }

    /// Adds a button that closes the tab, named `label` for assistive technologies, such
    /// as "Close". Delete closes the focused tab too. `on_close` removes the tab from the
    /// list the application builds the tabs from.
    pub fn closable(mut self, label: impl Into<String>, on_close: impl Fn() + 'static) -> Self {
        self.close = Some((label.into(), Rc::new(on_close)));
        self
    }

    /// Gives the tab's header `handle`, so the application can move focus to it.
    pub fn focus(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
        self
    }

    /// Changes the tab's header, the element that takes focus and has the tab's semantics,
    /// as it is built: for example to make it a drag source with
    /// [`Element::on_drag_start`] or to give it a context menu. The header already handles
    /// clicks and keys, and an element has one handler of each kind, so leave those alone.
    pub fn header(self, change: impl FnOnce(Element) -> Element + 'static) -> Self {
        *self.header.borrow_mut() = Some(Box::new(change));
        self
    }
}

/// Tabs activate on click and as the arrow keys move focus. The selection is a zero-based
/// index. An out-of-range index displays the first tab if there is one.
pub fn tabs(label: impl Into<String>, selected: impl Into<Binding<usize>>, tabs: Vec<Tab>) -> Tabs {
    Tabs {
        label: label.into(),
        selected: selected.into(),
        tabs,
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct Tabs {
    label: String,
    selected: Binding<usize>,
    tabs: Vec<Tab>,
}

impl View for Tabs {
    fn into_element(self) -> Element {
        let count = self.tabs.len();
        let selection = self.selected.clone();
        let active = memo(move || {
            let index = selection.get();
            if index < count { index } else { 0 }
        });
        let tabs: Rc<[_]> = self.tabs.into();
        let handles: Rc<[_]> = tabs
            .iter()
            .map(|tab| tab.focus.unwrap_or_default())
            .collect();
        let panel_ref = ElementRef::new();
        let look = use_look();
        let buttons = tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let focus = handles[index];
                let selected = self.selected.clone();
                let click = selected.clone();
                let handles = handles.clone();
                let close = tab.close.clone();
                let close_button = close.clone().map(|(label, on_close)| {
                    container(text("×"))
                        .padding(vitral_core::Edges {
                            left: 6.0,
                            right: 2.0,
                            ..vitral_core::Edges::default()
                        })
                        .cursor(CursorIcon::Pointer)
                        .semantics(Semantics::new(Role::Button).label(label))
                        .on_click(move |_| on_close())
                });
                let header = match close_button {
                    Some(button) => row((text(tab.label.clone()), button)),
                    None => row(text(tab.label.clone())),
                };
                let header = item(&look.tab, header, focus, move || active.get() == index)
                    .focus(focus)
                    .group_current(move || active.get() == index)
                    .semantics(
                        Semantics::new(Role::Tab)
                            .label(tab.label.clone())
                            .selected(move || active.get() == index)
                            .controls(panel_ref),
                    )
                    .on_click(move |_| click.set(index))
                    .on_key_down(move |event| {
                        if let (Key::Named(NamedKey::Delete), Some((_, on_close))) =
                            (&event.key, &close)
                        {
                            on_close();
                            return Propagation::Stop;
                        }
                        let next = match event.key {
                            Key::Named(NamedKey::ArrowLeft) => (index + count - 1) % count,
                            Key::Named(NamedKey::ArrowRight) => (index + 1) % count,
                            Key::Named(NamedKey::Home) => 0,
                            Key::Named(NamedKey::End) => count - 1,
                            Key::Named(NamedKey::Enter | NamedKey::Space) => index,
                            _ => return Propagation::Continue,
                        };
                        handles[next].focus();
                        selected.set(next);
                        Propagation::Stop
                    });
                match tab.header.borrow_mut().take() {
                    Some(change) => change(header),
                    None => header,
                }
            })
            .collect::<Vec<_>>();
        let bar = row(buttons)
            .focus_group()
            .semantics(Semantics::new(Role::TabList).label(self.label));
        let panel = dynamic(move || {
            tabs.get(active.get()).map_or_else(empty, |tab| {
                column((tab.panel)())
                    .semantics(Semantics::new(Role::TabPanel).label(tab.label.clone()))
                    .element_ref(panel_ref)
                    .grow(1.0)
                    .min_height(0.0)
            })
        })
        .grow(1.0)
        .min_height(0.0);
        column((bar, panel))
    }
}

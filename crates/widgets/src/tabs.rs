//! Tabs with application-owned active selection and lazy panels.

use crate::{Binding, advanced::item, look::use_look};
use std::rc::Rc;
use vitral_reactive::memo;
use vitral_view::{
    Element, ElementRef, FocusHandle, Key, NamedKey, Propagation, Role, Semantics, View, column,
    dynamic, empty, row, text,
};

pub struct Tab {
    label: String,
    panel: Rc<dyn Fn() -> Element>,
}

impl Tab {
    pub fn new<V: View>(label: impl Into<String>, panel: impl Fn() -> V + 'static) -> Self {
        Self {
            label: label.into(),
            panel: Rc::new(move || panel().into_element()),
        }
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
        let handles: Rc<[_]> = (0..count).map(|_| FocusHandle::new()).collect();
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
                item(&look.tab, row(text(tab.label.clone())), focus, move || {
                    active.get() == index
                })
                .focus(focus)
                .group_current(move || active.get() == index)
                .semantics(
                    Semantics::new(Role::Tab)
                        .selected(move || active.get() == index)
                        .controls(panel_ref),
                )
                .on_click(move |_| click.set(index))
                .on_key_down(move |event| {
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
                })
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

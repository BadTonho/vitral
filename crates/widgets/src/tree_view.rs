//! A virtualized tree with application-owned expansion and selection.

use crate::{
    Binding,
    advanced::{ItemFocus, item},
    look::use_look,
};
use std::rc::Rc;
use vitral_core::Edges;
use vitral_reactive::{Memo, memo};
use vitral_view::{
    Control, ControlCx, ControlEvent, Element, FocusHandle, ItemHeight, Key, NamedKey, Propagation,
    Role, ScrollHandle, SemanticAction, Semantics, View, dynamic, empty, row, text, virtual_list,
};

const HEIGHT: ItemHeight = ItemHeight::Fixed(28.0);

/// An application-owned node. Keys must be unique across the whole tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeItem<K> {
    pub key: K,
    pub label: String,
    pub children: Vec<Self>,
}

impl<K> TreeItem<K> {
    pub fn new(key: K, label: impl Into<String>) -> Self {
        Self {
            key,
            label: label.into(),
            children: Vec::new(),
        }
    }

    pub fn children(mut self, children: Vec<Self>) -> Self {
        self.children = children;
        self
    }
}

pub fn tree_view<K: Clone + PartialEq + 'static>(
    label: impl Into<String>,
    items: impl Fn() -> Vec<TreeItem<K>> + 'static,
    selection: impl Into<Binding<Option<K>>>,
    expanded: impl Into<Binding<Vec<K>>>,
) -> TreeView<K> {
    TreeView {
        label: label.into(),
        items: Rc::new(items),
        selection: selection.into(),
        expanded: expanded.into(),
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct TreeView<K> {
    label: String,
    items: Rc<dyn Fn() -> Vec<TreeItem<K>>>,
    selection: Binding<Option<K>>,
    expanded: Binding<Vec<K>>,
}

#[derive(Clone, PartialEq)]
struct Visible<K> {
    key: K,
    label: String,
    parent: Option<usize>,
    depth: usize,
    branch: bool,
}

fn flatten<K: Clone + PartialEq>(roots: Vec<TreeItem<K>>, expanded: &[K]) -> Vec<Visible<K>> {
    let mut pending = vec![(roots.into_iter(), None, 1)];
    let mut visible = Vec::new();
    while let Some((siblings, parent, depth)) = pending.last_mut() {
        let Some(node) = siblings.next() else {
            pending.pop();
            continue;
        };
        let owner = visible.len();
        let open = expanded.contains(&node.key);
        let depth = *depth;
        visible.push(Visible {
            key: node.key,
            label: node.label,
            parent: *parent,
            depth,
            branch: !node.children.is_empty(),
        });
        if open && !node.children.is_empty() {
            pending.push((node.children.into_iter(), Some(owner), depth + 1));
        }
    }
    visible
}

struct Model<K: Clone + 'static> {
    visible: Memo<Vec<Visible<K>>>,
    expanded: Binding<Vec<K>>,
    selection: Binding<Option<K>>,
    focus: FocusHandle,
    item_focus: ItemFocus<K>,
    scroll: ScrollHandle,
}

impl<K: Clone + PartialEq + 'static> Model<K> {
    fn open(&self, key: &K, open: bool) {
        let mut keys = self.expanded.get();
        let position = keys.iter().position(|item| item == key);
        match (open, position) {
            (true, None) => keys.push(key.clone()),
            (false, Some(position)) => {
                keys.remove(position);
            }
            _ => return,
        }
        self.expanded.set(keys);
    }

    fn navigate(&self, key: NamedKey) -> Propagation {
        let selection = self.selection.get();
        let expanded = self.expanded.get();
        let action = self.visible.with(|items| {
            let current = selection.and_then(|key| items.iter().position(|item| item.key == key));
            let index = current.unwrap_or(0);
            let item = items.get(index)?;
            let is_open = expanded.contains(&item.key);
            let next = match key {
                NamedKey::ArrowUp => index.saturating_sub(1),
                NamedKey::ArrowDown => {
                    if current.is_some() {
                        (index + 1).min(items.len() - 1)
                    } else {
                        0
                    }
                }
                NamedKey::Home => 0,
                NamedKey::End => items.len() - 1,
                NamedKey::ArrowLeft if item.branch && is_open => {
                    return Some((item.key.clone(), index, Some(false)));
                }
                NamedKey::ArrowLeft => item.parent.unwrap_or(index),
                NamedKey::ArrowRight if item.branch && !is_open => {
                    return Some((item.key.clone(), index, Some(true)));
                }
                NamedKey::ArrowRight if item.branch => (index + 1).min(items.len() - 1),
                NamedKey::Enter | NamedKey::Space if item.branch => {
                    return Some((item.key.clone(), index, Some(!is_open)));
                }
                _ => return None,
            };
            Some((items[next].key.clone(), next, None))
        });
        let Some((key, index, expansion)) = action else {
            return Propagation::Continue;
        };
        if let Some(expansion) = expansion {
            self.open(&key, expansion);
        }
        vitral_view::VirtualList::scroll_to_index(self.scroll, &HEIGHT, index);
        self.item_focus.request(key.clone());
        self.selection.set(Some(key));
        Propagation::Stop
    }
}

struct Branch<K: Clone + 'static> {
    model: Rc<Model<K>>,
    key: K,
    branch: bool,
}

impl<K: Clone + PartialEq + 'static> Control for Branch<K> {
    fn event(&self, _: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::Assistive(SemanticAction::Expand) if self.branch => {
                self.model.open(&self.key, true)
            }
            ControlEvent::Assistive(SemanticAction::Collapse) if self.branch => {
                self.model.open(&self.key, false)
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

fn tree_row<K: Clone + PartialEq + 'static>(model: Rc<Model<K>>, node: Visible<K>) -> Element {
    let key = node.key;
    let selected_key = key.clone();
    let binding = model.selection.clone();
    let focus = model.item_focus.handle(key.clone());
    let selected = move || binding.get().as_ref() == Some(&selected_key);
    let mut semantics = Semantics::new(Role::TreeItem)
        .label(node.label.clone())
        .level(node.depth)
        .selected(selected.clone());
    let disclosure = if node.branch {
        let expansion = model.expanded.clone();
        let expansion_key = key.clone();
        let expanded = move || expansion.get().contains(&expansion_key);
        semantics = semantics.expanded(expanded.clone());
        let toggle = model.clone();
        let toggle_key = key.clone();
        text(move || if expanded() { "▾" } else { "▸" })
            .width(18.0)
            .semantics_hidden()
            .on_click(move |_| {
                focus.focus();
                toggle.open(&toggle_key, !toggle.expanded.get().contains(&toggle_key));
                toggle.selection.set(Some(toggle_key.clone()));
            })
    } else {
        empty().width(18.0)
    };
    let content = row((disclosure, text(node.label))).padding(Edges {
        left: 14.0 * (node.depth - 1) as f32,
        ..Default::default()
    });
    let result = item(&use_look().tree_item, content, focus, selected);
    let branch = Branch {
        model: model.clone(),
        key: key.clone(),
        branch: node.branch,
    };
    result
        .semantics(semantics)
        .focus(focus)
        .tab_stop(false)
        .control(branch)
        .on_click(move |event| {
            focus.focus();
            if node.branch && event.click_count == 2 {
                model.open(&key, !model.expanded.get().contains(&key));
            }
            model.selection.set(Some(key.clone()));
        })
}

impl<K: Clone + PartialEq + 'static> View for TreeView<K> {
    fn into_element(self) -> Element {
        let expansion = self.expanded.clone();
        let visible = memo(move || flatten((self.items)(), &expansion.get()));
        let model = Rc::new(Model {
            visible,
            expanded: self.expanded,
            selection: self.selection,
            focus: FocusHandle::new(),
            scroll: ScrollHandle::new(),
            item_focus: ItemFocus::new(),
        });
        let rows = model.clone();
        virtual_list(
            move || visible.with(Vec::len),
            HEIGHT,
            move |index| {
                let node = memo(move || visible.with(|nodes| nodes.get(index).cloned()));
                let rows = rows.clone();
                dynamic(move || {
                    node.get()
                        .map_or_else(empty, |node| tree_row(rows.clone(), node))
                })
            },
        )
        .handle(model.scroll)
        .into_element()
        .semantics(Semantics::new(Role::Tree).label(self.label))
        .focus(model.focus)
        .tab_stop(true)
        .on_key_down(move |event| match event.key {
            Key::Named(key) => model.navigate(key),
            _ => Propagation::Continue,
        })
    }
}

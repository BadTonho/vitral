//! Turning element descriptions into live nodes, and removing them again.

use super::{
    ElementId, ViewError,
    focus::set_focus,
    node::{Change, EditorState, Node, NodeKind, ScrollNode, Shared, set_later, settle},
};
use crate::{
    builder::{Element, Kind},
    handles::{FocusRequest, FocusState, ScrollMetrics},
    prop::Prop,
};
use std::rc::{Rc, Weak};
use vitral_layout::Overflow;
use vitral_reactive::{Scope, current_scope, effect, untrack};
use vitral_render::BoxPaint;
use vitral_text::EditBuffer;

/// A child built by a [`ChildrenBuilder`]: its element and the scope that owns its effects.
pub(crate) struct ChildSlot {
    pub id: ElementId,
    scope: Scope,
}

/// What the closures of [`dynamic`](crate::dynamic) and [`for_each`](crate::for_each) use to
/// change an element's children.
pub(crate) struct ChildrenBuilder<'a> {
    tree: &'a Shared,
    parent: ElementId,
    owner: Option<Scope>,
}

impl ChildrenBuilder<'_> {
    /// Builds the element `view` returns. Signals and effects it creates belong to the child
    /// and live until [`ChildrenBuilder::remove`], not until the closure runs again.
    pub fn build(&mut self, view: impl FnOnce() -> Element) -> ChildSlot {
        untrack(|| {
            let scope = match self.owner {
                Some(owner) => owner.run(Scope::new),
                None => Scope::new(),
            };
            let id = scope.run(|| build(self.tree, view(), Some(self.parent)));
            ChildSlot { id, scope }
        })
    }

    /// Removes a child built earlier and stops its effects.
    pub fn remove(&mut self, slot: ChildSlot) {
        untrack(|| {
            slot.scope.dispose();
            remove_subtree(self.tree, slot.id);
        });
    }

    /// Makes `ids` the parent's children, in this order.
    pub fn set_order(&mut self, ids: &[ElementId]) {
        let mut inner = self.tree.borrow_mut();
        let Some(node) = inner.nodes.get_mut(self.parent) else {
            return;
        };
        if node.children == ids {
            return;
        }
        node.children = ids.to_vec();
        inner.layout.set_children(self.parent, ids);
        inner.needs_layout = true;
    }
}

/// Adds `element` and its children to the tree, inside a scope that owns their effects.
pub(crate) fn build(tree: &Shared, element: Element, parent: Option<ElementId>) -> ElementId {
    let scope = Scope::new();
    scope.run(|| build_in_scope(tree, element, parent))
}

fn build_in_scope(tree: &Shared, element: Element, parent: Option<ElementId>) -> ElementId {
    let Element {
        kind,
        mut layout,
        background,
        border,
        corners,
        shadow,
        hidden,
        disabled,
        text_style,
        text_color,
        clip,
        cursor,
        scroll,
        focus,
        interaction,
        children,
        handlers,
        input,
        bindings,
        binding_errors,
    } = element;

    // Children of a scroll container keep their size instead of shrinking to fit it.
    let parent_scrolls = parent.is_some_and(|parent| {
        tree.borrow()
            .nodes
            .get(parent)
            .is_some_and(|node| node.scroll.is_some())
    });
    if parent_scrolls && layout.shrink == 1.0 {
        layout.shrink = 0.0;
    }

    let mut content = None;
    let mut editor_spec = None;
    let mut children_fn = None;
    let node_kind = match kind {
        Kind::Container => NodeKind::Container,
        Kind::Text(text) => {
            content = Some(text);
            NodeKind::Text {
                content: String::new(),
                style: text_style.clone(),
                color: None,
            }
        }
        Kind::Editor(spec) => {
            let text = spec.value.get_untracked();
            let buffer = if spec.multiline {
                EditBuffer::multiline(text)
            } else {
                EditBuffer::new(text)
            };
            let editor = EditorState {
                buffer,
                value: spec.value,
                style: text_style.clone(),
                color: None,
                read_only: false,
                on_submit: spec.on_submit,
                preferred_x: None,
                scroll_x: 0.0,
                activity: tree.borrow().now(),
            };
            editor_spec = Some((spec.value, spec.read_only));
            NodeKind::Editor(Box::new(editor))
        }
        Kind::Children(build_children) => {
            children_fn = Some(build_children);
            NodeKind::Container
        }
    };
    let scroll_handle = scroll.map(|(handle, _)| handle);
    let scroll_node = scroll.map(|(handle, axes)| ScrollNode {
        handle,
        axes,
        metrics: ScrollMetrics::default(),
    });
    if scroll_node.is_some() {
        // A scroll container clips what it scrolls.
        if layout.overflow_x == Overflow::Visible {
            layout.overflow_x = Overflow::Clip;
        }
        if layout.overflow_y == Overflow::Visible {
            layout.overflow_y = Overflow::Clip;
        }
    }

    let id = {
        let mut inner = tree.borrow_mut();
        inner
            .errors
            .extend(binding_errors.into_iter().map(ViewError::Shortcut));
        let node = Node {
            kind: node_kind,
            layout,
            hidden: false,
            disabled: false,
            paint: BoxPaint::default(),
            shadow: None,
            clip: clip || scroll_node.is_some(),
            cursor,
            parent,
            children: Vec::new(),
            handlers,
            input,
            bindings,
            focus,
            interaction,
            scroll: scroll_node,
        };
        let (style, measured) = (node.effective_layout(), node.is_measured());
        let id = inner.nodes.insert(node);
        inner.layout.set_node(id, &style, measured);
        id
    };

    if let Some(content) = content {
        bind(tree, id, content, |node, value| {
            if let NodeKind::Text { content, .. } = &mut node.kind {
                *content = value;
            }
            Change::Measure
        });
    }
    if let Some(color) = text_color {
        bind(tree, id, color, |node, value| {
            match &mut node.kind {
                NodeKind::Text { color, .. } => *color = Some(value),
                NodeKind::Editor(editor) => editor.color = Some(value),
                NodeKind::Container => {}
            }
            Change::Paint
        });
    }
    if let Some(background) = background {
        bind(tree, id, background, |node, value| {
            node.paint.background = value;
            Change::Paint
        });
    }
    if let Some(border) = border {
        bind(tree, id, border, |node, value| {
            node.paint.border = value;
            Change::Paint
        });
    }
    if let Some(corners) = corners {
        bind(tree, id, corners, |node, value| {
            node.paint.corners = value;
            Change::Paint
        });
    }
    if let Some(shadow) = shadow {
        bind(tree, id, shadow, |node, value| {
            node.shadow = value;
            Change::Paint
        });
    }
    if let Some(hidden) = hidden {
        bind(tree, id, hidden, |node, value| {
            node.hidden = value;
            Change::Layout
        });
    }
    if let Some(disabled) = disabled {
        bind_disabled(tree, id, disabled);
    }
    if let Some((value, read_only)) = editor_spec {
        if let Some(read_only) = read_only {
            bind(tree, id, read_only, |node, value| {
                if let Some(editor) = node.editor_mut() {
                    editor.read_only = value;
                }
                Change::Paint
            });
        }
        // Text set from outside replaces the editor's content.
        let weak = Rc::downgrade(tree);
        effect(move || {
            let text = value.get();
            if let Some(tree) = weak.upgrade() {
                let mut inner = tree.borrow_mut();
                let changed = inner
                    .nodes
                    .get_mut(id)
                    .and_then(|node| node.editor_mut())
                    .filter(|editor| editor.buffer.text() != text)
                    .map(|editor| editor.buffer.set_text(text))
                    .is_some();
                if changed {
                    inner.layout.mark_dirty(id);
                    inner.needs_layout = true;
                }
            }
        });
    }
    if let Some(handle) = focus.handle {
        watch_focus_requests(tree, id, handle);
    }
    if let Some(handle) = scroll_handle {
        // Moves the content as soon as the offset changes, without a new layout.
        let weak: Weak<_> = Rc::downgrade(tree);
        effect(move || {
            let offset = handle.offset.get();
            if let Some(tree) = weak.upgrade() {
                let mut inner = tree.borrow_mut();
                inner.layout.set_scroll_offset(id, offset);
                inner.needs_paint = true;
                inner.scroll_dirty = true;
            }
        });
    }

    if let Some(mut build_children) = children_fn {
        let weak: Weak<_> = Rc::downgrade(tree);
        let owner = current_scope();
        effect(move || {
            let Some(tree) = weak.upgrade() else { return };
            let mut builder = ChildrenBuilder {
                tree: &tree,
                parent: id,
                owner,
            };
            build_children(&mut builder);
            settle(&tree);
        });
    } else {
        let child_ids: Vec<ElementId> = children
            .into_iter()
            .map(|child| build(tree, child, Some(id)))
            .collect();
        let mut inner = tree.borrow_mut();
        inner.layout.set_children(id, &child_ids);
        if let Some(node) = inner.nodes.get_mut(id) {
            node.children = child_ids;
        }
    }
    id
}

/// Stores a property, now and, for closures, again whenever the signals they read change.
fn bind<T: 'static>(
    tree: &Shared,
    id: ElementId,
    prop: Prop<T>,
    apply: fn(&mut Node, T) -> Change,
) {
    match prop {
        Prop::Static(value) => tree.borrow_mut().apply(id, value, apply),
        Prop::Dynamic(compute) => {
            let tree: Weak<_> = Rc::downgrade(tree);
            effect(move || {
                // Computed before borrowing the tree, so the closure may read anything.
                let value = compute();
                if let Some(tree) = tree.upgrade() {
                    tree.borrow_mut().apply(id, value, apply);
                    settle(&tree);
                }
            });
        }
    }
}

/// Stores whether the element is disabled, reports it to its interaction handle, and moves
/// focus out of it when it becomes disabled.
fn bind_disabled(tree: &Shared, id: ElementId, prop: Prop<bool>) {
    fn store(tree: &Shared, id: ElementId, disabled: bool) {
        let mut inner = tree.borrow_mut();
        inner.apply(id, disabled, |node, value| {
            node.disabled = value;
            Change::Paint
        });
        inner.update_interaction(id, |state, value| state.disabled = value, disabled);
        let focus_inside = inner
            .focused
            .is_some_and(|focused| inner.ancestors(focused).contains(&id));
        drop(inner);
        if disabled && focus_inside {
            set_focus(tree, None, false);
        }
        settle(tree);
    }
    match prop {
        Prop::Static(disabled) => store(tree, id, disabled),
        Prop::Dynamic(compute) => {
            let weak: Weak<_> = Rc::downgrade(tree);
            effect(move || {
                let disabled = compute();
                if let Some(tree) = weak.upgrade() {
                    store(&tree, id, disabled);
                }
            });
        }
    }
}

/// Moves focus when the application calls [`FocusHandle::focus`] or
/// [`FocusHandle::blur`](crate::FocusHandle::blur).
fn watch_focus_requests(tree: &Shared, id: ElementId, handle: crate::FocusHandle) {
    let weak = Rc::downgrade(tree);
    effect(move || {
        let request = handle.request.get();
        if request == FocusRequest::None {
            return;
        }
        handle.request.set(FocusRequest::None);
        let Some(tree) = weak.upgrade() else { return };
        match request {
            FocusRequest::Focus => set_focus(&tree, Some(id), true),
            FocusRequest::Blur => {
                if tree.borrow().focused == Some(id) {
                    set_focus(&tree, None, false);
                }
            }
            FocusRequest::None => {}
        }
    });
}

/// Removes an element and everything inside it from the tree.
pub(crate) fn remove_subtree(tree: &Shared, id: ElementId) {
    let mut inner = tree.borrow_mut();
    let parent = inner.nodes.get(id).and_then(|node| node.parent);
    let mut stack = vec![id];
    let mut removed = Vec::new();
    while let Some(current) = stack.pop() {
        if let Some(node) = inner.nodes.remove(current) {
            stack.extend(node.children.iter().copied());
            inner.layout.remove(current);
            if let Some(handle) = node.focus.handle
                && inner.focused == Some(current)
            {
                inner.defer(set_later(handle.state, FocusState::default()));
            }
            removed.push(current);
        }
    }
    if let Some(parent) = parent {
        let remaining = inner.nodes.get_mut(parent).map(|node| {
            node.children.retain(|child| *child != id);
            node.children.clone()
        });
        if let Some(remaining) = remaining {
            inner.layout.set_children(parent, &remaining);
        }
    }
    inner.hovered.retain(|hovered| !removed.contains(hovered));
    inner
        .pressed_chain
        .retain(|pressed| !removed.contains(pressed));
    if inner
        .pressed
        .is_some_and(|(pressed, _)| removed.contains(&pressed))
    {
        inner.pressed = None;
    }
    if inner
        .focused
        .is_some_and(|focused| removed.contains(&focused))
    {
        inner.focused = None;
        inner.focus_visible = false;
    }
    let drag_removed = match inner.drag {
        Some(super::node::Drag::Select { editor, .. }) => removed.contains(&editor),
        Some(super::node::Drag::Thumb { scroll, .. }) => removed.contains(&scroll),
        None => false,
    };
    if drag_removed {
        inner.drag = None;
    }
    if inner
        .reveal_caret
        .is_some_and(|editor| removed.contains(&editor))
    {
        inner.reveal_caret = None;
    }
    inner.needs_layout = true;
}

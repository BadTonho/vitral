//! Keyboard focus: moving it, Tab order and scrolling the focused element into view.

use super::{
    ElementId,
    node::{Inner, Node, Shared, set_later, settle, with_handler},
};
use crate::{
    action::FocusAction,
    builder::FocusChangeHandler,
    handles::{FocusState, reveal},
};
use vitral_core::{Point, Rect};

/// Moves focus to `target`, or removes it with `None`. `visible` tells whether the change
/// came from the keyboard, which shows a focus ring.
pub(crate) fn set_focus(tree: &Shared, target: Option<ElementId>, visible: bool) {
    let previous = {
        let mut inner = tree.borrow_mut();
        let target = target.filter(|id| inner.nodes.contains_key(*id));
        if inner.focused == target && inner.focus_visible == visible {
            return;
        }
        let previous = inner.focused;
        inner.focused = target;
        inner.focus_visible = visible && target.is_some();
        inner.pending_chord.clear();
        inner.needs_paint = true;
        let now = inner.now();
        if let Some(id) = target
            && let Some(editor) = inner.nodes.get_mut(id).and_then(Node::editor_mut)
        {
            editor.activity = now;
            // The caret of a long line may be out of sight; the next layout scrolls to it.
            inner.reveal_caret = Some(id);
        }
        for (id, focused) in [(previous, false), (target, true)] {
            let Some(id) = id else { continue };
            let visible = focused && inner.focus_visible;
            if let Some(handle) = inner.nodes.get(id).and_then(|node| node.focus.handle) {
                inner.defer(set_later(handle.state, FocusState { focused, visible }));
            }
            inner.update_interaction(id, |state, value| state.focused = value, focused);
            inner.update_interaction(id, |state, value| state.focus_visible = value, visible);
        }
        (previous, previous != target)
    };
    let (previous, changed) = previous;
    settle(tree);
    fn blur_slot(node: &mut Node) -> &mut Option<FocusChangeHandler> {
        &mut node.input.blur
    }
    fn focus_slot(node: &mut Node) -> &mut Option<FocusChangeHandler> {
        &mut node.input.focus
    }
    if let Some(previous) = previous.filter(|_| changed) {
        with_handler(tree, previous, blur_slot, |handler| handler());
    }
    if let Some(target) = target {
        if changed {
            with_handler(tree, target, focus_slot, |handler| handler());
        }
        if visible {
            let rect = tree.borrow().layout.rect(target);
            if let Some(rect) = rect {
                reveal_rect(tree, target, rect);
            }
        }
    }
    settle(tree);
}

/// The elements Tab stops at, in order, within the focus trap around the focused element.
fn tab_order(inner: &Inner) -> Vec<ElementId> {
    let trap = inner.focused.and_then(|focused| {
        inner
            .ancestors(focused)
            .into_iter()
            .find(|id| inner.nodes.get(*id).is_some_and(|node| node.focus.trap))
    });
    let mut order = Vec::new();
    let start = trap.or(inner.root);
    if let Some(start) = start {
        collect_tab_stops(inner, start, &mut order);
    }
    order
}

fn collect_tab_stops(inner: &Inner, id: ElementId, order: &mut Vec<ElementId>) {
    let Some(node) = inner.nodes.get(id) else {
        return;
    };
    if node.hidden || node.disabled {
        return;
    }
    if node.focus.focusable && !node.focus.skip_tab {
        order.push(id);
    }
    for &child in &node.children {
        collect_tab_stops(inner, child, order);
    }
}

/// Moves focus to the next or previous Tab stop, wrapping around.
pub(crate) fn move_focus(tree: &Shared, direction: FocusAction) {
    let target = {
        let inner = tree.borrow();
        let order = tab_order(&inner);
        if order.is_empty() {
            return;
        }
        let position = inner
            .focused
            .and_then(|focused| order.iter().position(|id| *id == focused));
        let last = order.len() - 1;
        let index = match (direction, position) {
            (FocusAction::Next, Some(index)) => {
                if index == last {
                    0
                } else {
                    index + 1
                }
            }
            (FocusAction::Previous, Some(index)) => {
                if index == 0 {
                    last
                } else {
                    index - 1
                }
            }
            (FocusAction::Next, None) => 0,
            (FocusAction::Previous, None) => last,
        };
        order[index]
    };
    set_focus(tree, Some(target), true);
}

/// Scrolls every scroll container around `id` as little as possible to show `rect`, given
/// in window coordinates.
pub(crate) fn reveal_rect(tree: &Shared, id: ElementId, rect: Rect) {
    let mut inner = tree.borrow_mut();
    let mut rect = rect;
    let ancestors = inner.ancestors(id);
    for ancestor in ancestors.into_iter().skip(1) {
        let Some(viewport) = inner.layout.rect(ancestor) else {
            continue;
        };
        let Some(scroll) = inner
            .nodes
            .get(ancestor)
            .and_then(|node| node.scroll.as_ref())
        else {
            continue;
        };
        let (handle, axes) = (scroll.handle, scroll.axes);
        let offset = inner.layout.scroll_offset(ancestor);
        let range = inner.layout.scroll_range(ancestor);
        // The rectangle relative to the content's top-left corner.
        let relative = Point::new(
            rect.origin.x - viewport.origin.x + offset.x,
            rect.origin.y - viewport.origin.y + offset.y,
        );
        let axis = |enabled: bool, current: f32, size: f32, start: f32, length: f32, max: f32| {
            if enabled {
                reveal(current, size, start, length).clamp(0.0, max.max(0.0))
            } else {
                current
            }
        };
        let next = Point::new(
            axis(
                axes.horizontal(),
                offset.x,
                viewport.size.width,
                relative.x,
                rect.size.width,
                range.width,
            ),
            axis(
                axes.vertical(),
                offset.y,
                viewport.size.height,
                relative.y,
                rect.size.height,
                range.height,
            ),
        );
        if next != offset {
            inner.defer(set_later(handle.offset, next));
            // Outer containers see the rectangle where this one moves it.
            rect = rect.translated(Point::new(offset.x - next.x, offset.y - next.y));
        }
    }
}

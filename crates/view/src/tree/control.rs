//! Calling controls, pointer capture and moving through focus groups.

use super::{
    ElementId,
    focus::set_focus,
    node::{Drag, Inner, Shared, settle},
};
use crate::{
    control::{ControlCx, ControlEvent, GroupStep, SharedControl},
    event::{PointerEvent, Propagation},
};
use vitral_core::Point;

/// Sends `event` to the element's control, with the tree released. Returns
/// [`Propagation::Continue`] when it has none.
pub(crate) fn send(tree: &Shared, id: ElementId, event: &ControlEvent<'_>) -> Propagation {
    let Some(control) = control_of(&tree.borrow(), id) else {
        return Propagation::Continue;
    };
    let mut cx = ControlCx { tree, id };
    let result = control.event(&mut cx, event);
    settle(tree);
    result
}

fn control_of(inner: &Inner, id: ElementId) -> Option<SharedControl> {
    inner.nodes.get(id)?.control.clone()
}

/// A pointer event for the element `id`.
pub(crate) fn pointer_event(
    tree: &Shared,
    id: ElementId,
    position: Point,
    click_count: u32,
) -> PointerEvent {
    let origin = tree
        .borrow()
        .layout
        .rect(id)
        .map(|rect| rect.origin)
        .unwrap_or_default();
    PointerEvent {
        position,
        local: position - origin,
        button: Some(crate::event::MouseButton::Left),
        click_count,
    }
}

pub(crate) fn capture(tree: &Shared, id: ElementId) {
    let mut inner = tree.borrow_mut();
    if inner.nodes.contains_key(id) && !inner.is_disabled(id) {
        inner.drag = Some(Drag::Capture { id });
    }
}

/// Ends the pointer capture, telling the control it was not released.
pub(crate) fn cancel_capture(tree: &Shared) {
    let captured = {
        let mut inner = tree.borrow_mut();
        match inner.drag {
            Some(Drag::Capture { id }) => {
                inner.drag = None;
                inner.needs_paint = true;
                Some(id)
            }
            _ => None,
        }
    };
    if let Some(id) = captured {
        send(tree, id, &ControlEvent::PointerCancel);
    }
}

pub(crate) fn set_pressed(tree: &Shared, id: ElementId, pressed: bool) {
    tree.borrow_mut()
        .update_interaction(id, |state, value| state.pressed = value, pressed);
    settle(tree);
}

/// The nearest element around `id`, itself excluded, that is a focus group.
pub(super) fn group_of(inner: &Inner, id: ElementId) -> Option<ElementId> {
    inner.ancestors(id).into_iter().skip(1).find(|ancestor| {
        inner
            .nodes
            .get(*ancestor)
            .is_some_and(|node| node.focus.group)
    })
}

/// The focusable elements of a group that can take focus now, in order. Members of groups
/// nested inside it belong to those.
fn members(inner: &Inner, group: ElementId) -> Vec<ElementId> {
    fn collect(inner: &Inner, id: ElementId, out: &mut Vec<ElementId>) {
        let Some(node) = inner.nodes.get(id) else {
            return;
        };
        if node.hidden || node.disabled {
            return;
        }
        if node.focus.focusable {
            out.push(id);
        }
        if !node.focus.group {
            for &child in &node.children {
                collect(inner, child, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(node) = inner.nodes.get(group) {
        for &child in &node.children {
            collect(inner, child, &mut out);
        }
    }
    out
}

pub(crate) fn focus_in_group(tree: &Shared, id: ElementId, step: GroupStep) -> Option<ElementId> {
    let target = {
        let inner = tree.borrow();
        let members = members(&inner, group_of(&inner, id)?);
        let position = members.iter().position(|member| *member == id)?;
        let count = members.len();
        let index = match step {
            GroupStep::Previous => (position + count - 1) % count,
            GroupStep::Next => (position + 1) % count,
            GroupStep::First => 0,
            GroupStep::Last => count - 1,
        };
        members[index]
    };
    if target == id {
        return None;
    }
    set_focus(tree, Some(target), true);
    send(tree, target, &ControlEvent::GroupFocus);
    Some(target)
}

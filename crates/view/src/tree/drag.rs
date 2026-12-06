//! Internal drag-and-drop and external OS file drop dispatch and preview painting.

use super::{
    ElementId,
    node::{Inner, Shared, settle, with_handler},
};
use crate::event::{
    CursorIcon, DragEndEvent, DragEvent, DragPayload, DropEffect, FileDropEvent, MouseButton,
    PointerEvent,
};
use std::path::PathBuf;
use vitral_core::{Border, Corners, Point, Rect, Shadow, Size};
use vitral_render::{BoxPaint, Scene};

/// How far the pointer must move (in logical pixels) while holding the left mouse button
/// before an internal drag begins, so ordinary clicks are never swallowed.
pub(crate) const DRAG_THRESHOLD: f32 = 5.0;

/// State of an internal element-to-element drag.
pub(crate) enum DndState {
    Pending {
        source: ElementId,
        origin: Point,
    },
    Active {
        source: ElementId,
        payload: DragPayload,
        label: Option<String>,
        target: Option<ElementId>,
        effect: DropEffect,
        position: Point,
    },
}

/// State of an external OS file drag hovering over the window.
#[derive(Default)]
pub(crate) struct FileDragState {
    pub target: Option<ElementId>,
    pub accepted: bool,
}

fn target_size(tree: &Shared, id: ElementId) -> Size {
    tree.borrow()
        .layout
        .rect(id)
        .map_or(Size::default(), |rect| rect.size)
}

fn local_point(tree: &Shared, id: ElementId, position: Point) -> Point {
    tree.borrow()
        .layout
        .rect(id)
        .map_or(position, |rect| position - rect.origin)
}

/// If the pressed hit chain contains an element with `on_drag_start`, records a pending drag.
pub(crate) fn maybe_begin_pending(tree: &Shared, chain: &[ElementId], position: Point) {
    let source = {
        let inner = tree.borrow();
        chain.iter().copied().find(|&id| {
            inner
                .nodes
                .get(id)
                .is_some_and(|node| node.drag.drag_start.is_some())
        })
    };
    if let Some(source) = source {
        tree.borrow_mut().dnd = Some(DndState::Pending {
            source,
            origin: position,
        });
    }
}

/// Handles pointer movement during a pending or active internal drag. Returns `true` when
/// an active drag consumed the movement.
pub(crate) fn pointer_moved(tree: &Shared, position: Point) -> bool {
    let transition = {
        let inner = tree.borrow();
        match &inner.dnd {
            Some(DndState::Pending { source, origin }) => {
                let dx = position.x - origin.x;
                let dy = position.y - origin.y;
                if dx * dx + dy * dy >= DRAG_THRESHOLD * DRAG_THRESHOLD {
                    Some((*source, *origin))
                } else {
                    return false;
                }
            }
            Some(DndState::Active { .. }) => None,
            None => return false,
        }
    };

    if let Some((source, origin)) = transition {
        let event = PointerEvent {
            position: origin,
            local: local_point(tree, source, origin),
            button: Some(MouseButton::Left),
            click_count: 1,
        };
        let mut started = None;
        with_handler(
            tree,
            source,
            |node| &mut node.drag.drag_start,
            |handler| started = handler(&event),
        );
        settle(tree);
        let Some(start) = started else {
            tree.borrow_mut().dnd = None;
            return false;
        };
        {
            let mut inner = tree.borrow_mut();
            // Dragging takes over from a normal click.
            inner.pressed = None;
            inner.release_pressed();
            inner.dnd = Some(DndState::Active {
                source,
                payload: start.payload,
                label: start.label,
                target: None,
                effect: DropEffect::None,
                position,
            });
            inner.needs_paint = true;
        }
        settle(tree);
    }

    update_active_target(tree, position);
    true
}

fn update_active_target(tree: &Shared, position: Point) {
    let (payload, previous_target) = {
        let mut inner = tree.borrow_mut();
        let (payload, previous_target) = {
            let Some(DndState::Active {
                payload,
                target,
                position: pos,
                ..
            }) = &mut inner.dnd
            else {
                return;
            };
            *pos = position;
            (payload.clone(), *target)
        };
        inner.needs_paint = true;
        (payload, previous_target)
    };

    let chain = tree.borrow().input_chain(position);
    let next_target = {
        let inner = tree.borrow();
        chain.iter().copied().find(|&id| {
            inner.nodes.get(id).is_some_and(|node| {
                node.drag.drag_over.is_some()
                    || node.drag.drop.is_some()
                    || node.drag.drag_enter.is_some()
            })
        })
    };

    if previous_target != next_target {
        if let Some(old) = previous_target {
            with_handler(tree, old, |node| &mut node.drag.drag_leave, |h| h());
            settle(tree);
        }
        if let Some(new_id) = next_target {
            let event = DragEvent {
                position,
                local: local_point(tree, new_id, position),
                size: target_size(tree, new_id),
                payload: payload.clone(),
            };
            with_handler(
                tree,
                new_id,
                |node| &mut node.drag.drag_enter,
                |h| h(&event),
            );
            settle(tree);
        }
    }

    let effect = if let Some(target_id) = next_target {
        let event = DragEvent {
            position,
            local: local_point(tree, target_id, position),
            size: target_size(tree, target_id),
            payload,
        };
        let mut effect = None;
        with_handler(
            tree,
            target_id,
            |node| &mut node.drag.drag_over,
            |h| effect = Some(h(&event)),
        );
        settle(tree);
        match effect {
            Some(eff) => eff,
            None => {
                // Target defines `on_drop` without `on_drag_over`: accept as Move by default.
                if tree
                    .borrow()
                    .nodes
                    .get(target_id)
                    .is_some_and(|n| n.drag.drop.is_some())
                {
                    DropEffect::Move
                } else {
                    DropEffect::None
                }
            }
        }
    } else {
        DropEffect::None
    };

    if let Some(DndState::Active {
        target,
        effect: current_effect,
        ..
    }) = &mut tree.borrow_mut().dnd
    {
        *target = next_target;
        *current_effect = effect;
    }
}

/// Finishes an internal drag on pointer release. Returns `true` if an active drag was
/// completed (consuming the release so no click fires).
pub(crate) fn pointer_released(tree: &Shared, position: Point) -> bool {
    let state = tree.borrow_mut().dnd.take();
    let Some(state) = state else {
        return false;
    };
    let DndState::Active {
        source,
        payload,
        target,
        effect,
        ..
    } = state
    else {
        return false;
    };

    tree.borrow_mut().needs_paint = true;

    let mut final_effect = DropEffect::None;
    if let Some(target_id) = target {
        if effect != DropEffect::None {
            let event = DragEvent {
                position,
                local: local_point(tree, target_id, position),
                size: target_size(tree, target_id),
                payload,
            };
            let mut dropped = None;
            with_handler(
                tree,
                target_id,
                |node| &mut node.drag.drop,
                |h| dropped = Some(h(&event)),
            );
            settle(tree);
            final_effect = dropped.unwrap_or(effect);
        }
        with_handler(tree, target_id, |node| &mut node.drag.drag_leave, |h| h());
        settle(tree);
    }

    let outside = tree.borrow().laid_out_size.is_some_and(|size| {
        position.x < 0.0
            || position.y < 0.0
            || position.x >= size.width
            || position.y >= size.height
    });
    let end = DragEndEvent {
        effect: final_effect,
        cancelled: false,
        position,
        outside,
    };
    with_handler(tree, source, |node| &mut node.drag.drag_end, |h| h(&end));
    settle(tree);
    true
}

/// Cancels any pending or active internal drag (e.g. via Escape or focus loss). Returns
/// `true` if an active drag was cancelled.
pub(crate) fn cancel(tree: &Shared) -> bool {
    let state = tree.borrow_mut().dnd.take();
    let Some(state) = state else {
        return false;
    };
    let DndState::Active {
        source,
        target,
        position,
        ..
    } = state
    else {
        return false;
    };
    tree.borrow_mut().needs_paint = true;
    if let Some(target_id) = target {
        with_handler(tree, target_id, |node| &mut node.drag.drag_leave, |h| h());
        settle(tree);
    }
    let end = DragEndEvent {
        effect: DropEffect::None,
        cancelled: true,
        position,
        outside: false,
    };
    with_handler(tree, source, |node| &mut node.drag.drag_end, |h| h(&end));
    settle(tree);
    true
}

/// Cursor shape while an internal drag is active.
pub(crate) fn cursor_icon(inner: &Inner) -> Option<CursorIcon> {
    let Some(DndState::Active { effect, .. }) = &inner.dnd else {
        return None;
    };
    Some(match effect {
        DropEffect::Move => CursorIcon::Grabbing,
        DropEffect::Copy => CursorIcon::Copy,
        DropEffect::None => CursorIcon::NotAllowed,
    })
}

/// Paints a floating badge next to the pointer when an active drag provides a label.
pub(crate) fn paint_preview(inner: &Inner, scene: &mut Scene) {
    let Some(DndState::Active {
        label: Some(label),
        position,
        effect,
        ..
    }) = &inner.dnd
    else {
        return;
    };
    let style = &inner.theme.typography.body;
    let measured = inner.text.borrow_mut().measure(label, style, None);
    let pad_x = 10.0;
    let pad_y = 6.0;
    let rect = Rect::new(
        position.x + 14.0,
        position.y + 14.0,
        measured.width.ceil() + pad_x * 2.0,
        measured.height.ceil() + pad_y * 2.0,
    );
    let corners = Corners::all(inner.theme.shape.radii.medium);
    let border_color = match effect {
        DropEffect::Move | DropEffect::Copy => inner.theme.colors.accent,
        DropEffect::None => inner.theme.colors.border,
    };
    scene.draw_shadow(
        rect,
        corners,
        Shadow::new(
            Point::new(0.0, 4.0),
            12.0,
            0.0,
            vitral_core::Color::rgba(0.0, 0.0, 0.0, 0.25),
        ),
    );
    scene.draw_box(
        rect,
        BoxPaint {
            background: inner.theme.colors.raised_surface,
            corners,
            border: Border::new(1.0, border_color),
        },
    );
    let layout = inner
        .text
        .borrow_mut()
        .layout(label, style, Some(measured.width.ceil() + 1.0));
    scene.draw_text(
        layout,
        Point::new(rect.origin.x + pad_x, rect.origin.y + pad_y),
        inner.theme.colors.text,
    );
}

// ---- external OS file drop --------------------------------------------------------------

pub(crate) fn files_hovered(tree: &Shared, position: Point, paths: Vec<PathBuf>) {
    let chain = tree.borrow().input_chain(position);
    let next_target = {
        let inner = tree.borrow();
        chain.iter().copied().find(|&id| {
            inner
                .nodes
                .get(id)
                .is_some_and(|node| node.drag.file_hover.is_some() || node.drag.file_drop.is_some())
        })
    };
    let previous = tree.borrow().file_drag.target;
    if previous != next_target
        && let Some(old) = previous
    {
        with_handler(tree, old, |node| &mut node.drag.file_leave, |h| h());
        settle(tree);
    }

    let mut accepted = false;
    if let Some(target) = next_target {
        let event = FileDropEvent {
            position,
            local: local_point(tree, target, position),
            paths,
        };
        let mut called = false;
        with_handler(
            tree,
            target,
            |node| &mut node.drag.file_hover,
            |h| {
                called = true;
                accepted = h(&event);
            },
        );
        if !called {
            accepted = true;
        }
        settle(tree);
    }

    let mut inner = tree.borrow_mut();
    inner.file_drag.target = next_target;
    inner.file_drag.accepted = accepted;
}

pub(crate) fn files_dropped(tree: &Shared, position: Point, paths: Vec<PathBuf>) {
    let chain = tree.borrow().input_chain(position);
    let target = {
        let inner = tree.borrow();
        chain.iter().copied().find(|&id| {
            inner
                .nodes
                .get(id)
                .is_some_and(|n| n.drag.file_drop.is_some())
        })
    };
    let previous = tree.borrow_mut().file_drag.target.take();
    tree.borrow_mut().file_drag.accepted = false;

    if let Some(old) = previous {
        with_handler(tree, old, |node| &mut node.drag.file_leave, |h| h());
        settle(tree);
    }

    if let Some(target) = target {
        let event = FileDropEvent {
            position,
            local: local_point(tree, target, position),
            paths,
        };
        with_handler(tree, target, |node| &mut node.drag.file_drop, |h| h(&event));
        settle(tree);
    }
}

pub(crate) fn files_hover_cancelled(tree: &Shared) {
    let previous = tree.borrow_mut().file_drag.target.take();
    tree.borrow_mut().file_drag.accepted = false;
    if let Some(old) = previous {
        with_handler(tree, old, |node| &mut node.drag.file_leave, |h| h());
        settle(tree);
    }
}

//! Pointer input: hit testing, hover, presses, clicks, drags and the wheel.

use super::{
    ElementId, control,
    control::pointer_event,
    editor,
    focus::set_focus,
    node::{Drag, Inner, Node, Shared, set_later, settle},
    overlay,
};
use crate::{
    builder::Handler,
    control::ControlEvent,
    event::{
        CursorIcon, Modifiers, MouseButton, PointerEvent, Propagation, ScrollDelta, WheelEvent,
    },
};
use vitral_core::Point;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HandlerKind {
    Click,
    Down,
    Up,
    Move,
    Enter,
    Leave,
}

fn slot(node: &mut Node, kind: HandlerKind) -> &mut Option<Handler> {
    let handlers = &mut node.handlers;
    match kind {
        HandlerKind::Click => &mut handlers.click,
        HandlerKind::Down => &mut handlers.down,
        HandlerKind::Up => &mut handlers.up,
        HandlerKind::Move => &mut handlers.moved,
        HandlerKind::Enter => &mut handlers.enter,
        HandlerKind::Leave => &mut handlers.leave,
    }
}

impl Inner {
    /// The element under `point` and its ancestors, deepest first.
    ///
    /// Overlays are above everything, and their chains end at their root.
    pub(crate) fn hit_chain(&self, point: Point) -> Vec<ElementId> {
        let mut chain = Vec::new();
        let overlays = self.overlays_above_modal().unwrap_or(&self.overlays);
        for &overlay in overlays.iter().rev() {
            if self.is_overlay_shown(overlay) && self.hit(overlay, point, &mut chain) {
                return chain;
            }
        }
        if self.top_modal().is_none()
            && let Some(root) = self.root
        {
            self.hit(root, point, &mut chain);
        }
        chain
    }

    pub(super) fn hit(&self, id: ElementId, point: Point, chain: &mut Vec<ElementId>) -> bool {
        let (Some(node), Some(rect)) = (self.nodes.get(id), self.layout.rect(id)) else {
            return false;
        };
        if node.hidden || node.pointer_transparent {
            return false;
        }
        let inside = rect.contains(point);
        // Children may draw outside their parent unless it clips, so they are tested first,
        // the last drawn (topmost) first.
        if inside || !node.clip {
            for &child in node.children.iter().rev() {
                if self.hit(child, point, chain) {
                    chain.push(id);
                    return true;
                }
            }
        }
        if inside {
            chain.push(id);
        }
        inside
    }

    /// The hit chain without disabled elements and what is inside them.
    pub(crate) fn input_chain(&self, point: Point) -> Vec<ElementId> {
        let chain = self.hit_chain(point);
        // An overlay is disabled with its owner, which is not in its chain.
        if chain.last().is_some_and(|&top| self.is_disabled(top)) {
            return Vec::new();
        }
        self.enabled_part(&chain).to_vec()
    }

    /// The part of a chain, deepest first, that is outside every disabled element.
    fn enabled_part<'a>(&self, chain: &'a [ElementId]) -> &'a [ElementId] {
        let start = chain
            .iter()
            .rposition(|id| self.nodes.get(*id).is_some_and(|node| node.disabled))
            .map_or(0, |disabled| disabled + 1);
        &chain[start..]
    }

    /// Shows the elements pressed for a click as pressed only while the pointer is over
    /// them, so dragging away shows that releasing there does nothing.
    fn track_pressed(&mut self, chain: &[ElementId]) {
        for id in self.pressed_chain.clone() {
            let over = chain.contains(&id);
            self.update_interaction(id, |state, value| state.pressed = value, over);
        }
    }

    fn nearest(&mut self, chain: &[ElementId], kind: HandlerKind) -> Option<ElementId> {
        chain.iter().copied().find(|&id| {
            self.nodes.get_mut(id).is_some_and(|node| {
                let control = kind == HandlerKind::Click
                    && node
                        .control
                        .as_ref()
                        .is_some_and(|control| control.is_clickable());
                control || slot(node, kind).is_some()
            })
        })
    }

    /// The shape of the pointer: dragging decides, then the nearest element under the pointer
    /// that sets one.
    pub(crate) fn cursor_icon(&self) -> CursorIcon {
        if let Some(icon) = super::drag::cursor_icon(self) {
            return icon;
        }
        match self.drag {
            Some(Drag::Select { .. }) => return CursorIcon::Text,
            Some(Drag::Thumb { .. }) => return CursorIcon::Default,
            // The captor keeps its shape wherever the pointer goes.
            Some(Drag::Capture { id }) => {
                return self
                    .ancestors(id)
                    .iter()
                    .find_map(|id| self.nodes.get(*id).and_then(|node| node.cursor))
                    .unwrap_or_default();
            }
            None => {}
        }
        let hovered = self.enabled_part(&self.hovered);
        let over_scrollbar = hovered.iter().any(|id| {
            self.scrollbars(*id)
                .iter()
                .any(|bar| bar.track.contains(self.pointer))
        });
        if over_scrollbar {
            return CursorIcon::Default;
        }
        hovered
            .iter()
            .find_map(|id| self.nodes.get(*id).and_then(|node| node.cursor))
            .unwrap_or_default()
    }
}

fn call(
    tree: &Shared,
    id: ElementId,
    kind: HandlerKind,
    position: Point,
    button: Option<MouseButton>,
    click_count: u32,
) {
    let origin = tree
        .borrow()
        .layout
        .rect(id)
        .map(|rect| rect.origin)
        .unwrap_or_default();
    let event = PointerEvent {
        position,
        local: position - origin,
        button,
        click_count,
    };
    let taken = tree
        .borrow_mut()
        .nodes
        .get_mut(id)
        .and_then(|node| slot(node, kind).take());
    let Some(mut handler) = taken else {
        return;
    };
    handler(&event);
    if let Some(node) = tree.borrow_mut().nodes.get_mut(id) {
        let slot = slot(node, kind);
        if slot.is_none() {
            *slot = Some(handler);
        }
    }
    settle(tree);
}

fn dispatch_nearest(
    tree: &Shared,
    chain: &[ElementId],
    kind: HandlerKind,
    position: Point,
    button: Option<MouseButton>,
    click_count: u32,
) {
    let target = tree.borrow_mut().nearest(chain, kind);
    if let Some(target) = target {
        call(tree, target, kind, position, button, click_count);
    }
}

fn update_hover(tree: &Shared, chain: Vec<ElementId>, position: Point) {
    let previous = {
        let mut inner = tree.borrow_mut();
        inner.pointer = position;
        let previous = std::mem::replace(&mut inner.hovered, chain.clone());
        for &id in previous.iter().filter(|id| !chain.contains(id)) {
            inner.update_interaction(id, |state, value| state.hovered = value, false);
        }
        for &id in chain.iter().filter(|id| !previous.contains(id)) {
            inner.update_interaction(id, |state, value| state.hovered = value, true);
        }
        previous
    };
    settle(tree);
    // Leave from the deepest element outward, then enter from the outermost inward.
    for &id in previous.iter().filter(|id| !chain.contains(id)) {
        call(tree, id, HandlerKind::Leave, position, None, 0);
    }
    for &id in chain.iter().rev().filter(|id| !previous.contains(id)) {
        let enabled = {
            let inner = tree.borrow();
            inner.nodes.contains_key(id) && !inner.is_disabled(id)
        };
        if enabled {
            control::send(tree, id, &ControlEvent::PointerEnter);
        }
        call(tree, id, HandlerKind::Enter, position, None, 0);
    }
}

pub(crate) fn moved(tree: &Shared, position: Point) {
    let hit = tree.borrow().hit_chain(position);
    update_hover(tree, hit.clone(), position);
    let drag = tree.borrow().drag;
    match drag {
        Some(Drag::Capture { id }) => {
            let event = pointer_event(tree, id, position, 0);
            control::send(tree, id, &ControlEvent::PointerDrag(&event));
            return;
        }
        Some(Drag::Select {
            editor: id,
            unit,
            anchor,
        }) => {
            editor::drag(tree, id, unit, anchor, position);
            settle(tree);
            return;
        }
        Some(Drag::Thumb {
            scroll,
            vertical,
            grab,
        }) => {
            drag_thumb(tree, scroll, vertical, grab, position);
            settle(tree);
            return;
        }
        None => {}
    }
    if super::drag::pointer_moved(tree, position) {
        return;
    }
    tree.borrow_mut().track_pressed(&hit);
    settle(tree);
    let chain = tree.borrow().input_chain(position);
    dispatch_nearest(tree, &chain, HandlerKind::Move, position, None, 0);
}

/// Moves a scroll container so its thumb follows the pointer.
fn drag_thumb(tree: &Shared, scroll: ElementId, vertical: bool, grab: f32, position: Point) {
    let mut inner = tree.borrow_mut();
    let Some(bar) = inner
        .scrollbars(scroll)
        .into_iter()
        .find(|bar| bar.vertical == vertical)
    else {
        return;
    };
    let Some(handle) = inner
        .nodes
        .get(scroll)
        .and_then(|node| node.scroll.as_ref())
        .map(|scroll| scroll.handle)
    else {
        return;
    };
    let range = inner.layout.scroll_range(scroll);
    let mut offset = inner.layout.scroll_offset(scroll);
    let travel = bar.travel();
    if travel > 0.0 {
        if vertical {
            let start = position.y - grab - bar.track.origin.y - 2.0;
            offset.y = (start / travel * range.height).clamp(0.0, range.height);
        } else {
            let start = position.x - grab - bar.track.origin.x - 2.0;
            offset.x = (start / travel * range.width).clamp(0.0, range.width);
        }
    }
    inner.defer(set_later(handle.offset, offset));
}

/// A press on a scrollbar: grabs the thumb, or pages toward the pointer on the track.
/// Returns whether the press was on a scrollbar.
fn press_scrollbar(tree: &Shared, chain: &[ElementId], position: Point) -> bool {
    let mut inner = tree.borrow_mut();
    for &id in chain {
        for bar in inner.scrollbars(id) {
            if !bar.track.contains(position) {
                continue;
            }
            if bar.thumb.contains(position) {
                let grab = if bar.vertical {
                    position.y - bar.thumb.origin.y
                } else {
                    position.x - bar.thumb.origin.x
                };
                inner.drag = Some(Drag::Thumb {
                    scroll: id,
                    vertical: bar.vertical,
                    grab,
                });
                inner.needs_paint = true;
                return true;
            }
            let Some(rect) = inner.layout.rect(id) else {
                return true;
            };
            let Some(handle) = inner.nodes.get(id).and_then(|node| node.scroll.as_ref()) else {
                return true;
            };
            let handle = handle.handle;
            let range = inner.layout.scroll_range(id);
            let mut offset = inner.layout.scroll_offset(id);
            if bar.vertical {
                let page = rect.size.height;
                let direction = if position.y < bar.thumb.origin.y {
                    -1.0
                } else {
                    1.0
                };
                offset.y = (offset.y + direction * page).clamp(0.0, range.height);
            } else {
                let page = rect.size.width;
                let direction = if position.x < bar.thumb.origin.x {
                    -1.0
                } else {
                    1.0
                };
                offset.x = (offset.x + direction * page).clamp(0.0, range.width);
            }
            inner.defer(set_later(handle.offset, offset));
            return true;
        }
    }
    false
}

pub(crate) fn pressed(tree: &Shared, position: Point, button: MouseButton, modifiers: Modifiers) {
    if overlay::press_outside(tree, position) {
        tree.borrow_mut().swallowed = Some(button);
        return;
    }
    let hover_chain = tree.borrow().hit_chain(position);
    update_hover(tree, hover_chain, position);
    let chain = tree.borrow().input_chain(position);
    let clicks = {
        let mut inner = tree.borrow_mut();
        let now = inner.now();
        inner.clicks.press(now, position, button)
    };
    if button == MouseButton::Left && press_scrollbar(tree, &chain, position) {
        settle(tree);
        return;
    }

    // Focus moves to the nearest focusable element under the pointer, or leaves, unless an
    // element on the way there keeps it where it is.
    let focus_target = {
        let inner = tree.borrow();
        let mut target = Some(None);
        for node in chain
            .iter()
            .filter_map(|id| inner.nodes.get(*id).map(|node| (*id, node)))
        {
            let (id, node) = node;
            if node.focus.keep_on_click {
                target = None;
                break;
            }
            if node.focus.focusable {
                target = Some(Some(id));
                break;
            }
        }
        target
    };
    if let Some(target) = focus_target {
        set_focus(tree, target, false);
    }

    // Only the left button shows elements pressed and clicks them.
    if button == MouseButton::Left {
        let mut inner = tree.borrow_mut();
        let pressed: Vec<ElementId> = chain
            .iter()
            .copied()
            .filter(|id| {
                inner
                    .nodes
                    .get(*id)
                    .is_some_and(|node| node.interaction.is_some())
            })
            .collect();
        for &id in &pressed {
            inner.update_interaction(id, |state, value| state.pressed = value, true);
        }
        inner.pressed_chain = pressed;
    }
    settle(tree);

    if button == MouseButton::Left {
        press_controls(tree, &chain, position, clicks);
    }

    let editor_target = {
        let inner = tree.borrow();
        chain.first().copied().filter(|id| {
            inner
                .nodes
                .get(*id)
                .is_some_and(|node| node.editor().is_some())
        })
    };
    if let Some(id) = editor_target
        && button == MouseButton::Left
    {
        editor::press(tree, id, position, clicks, modifiers.shift);
        settle(tree);
    }

    if button == MouseButton::Left {
        let target = tree.borrow_mut().nearest(&chain, HandlerKind::Click);
        tree.borrow_mut().pressed = target;
        if tree.borrow().drag.is_none() {
            super::drag::maybe_begin_pending(tree, &chain, position);
        }
    }
    dispatch_nearest(
        tree,
        &chain,
        HandlerKind::Down,
        position,
        Some(button),
        clicks,
    );
}

/// Asks the nearest element of `chain` that offers a context menu to show it at
/// `position`. Returns whether one did.
pub(crate) fn context_menu(tree: &Shared, chain: &[ElementId], position: Point) -> bool {
    for &id in chain {
        let called = super::node::with_handler(
            tree,
            id,
            |node| &mut node.input.context_menu,
            |handler| handler(position),
        );
        if called {
            settle(tree);
            return true;
        }
    }
    false
}

/// Offers a press to the controls under the pointer, from the deepest, until one uses it.
fn press_controls(tree: &Shared, chain: &[ElementId], position: Point, clicks: u32) {
    for &id in chain {
        let event = pointer_event(tree, id, position, clicks);
        if control::send(tree, id, &ControlEvent::PointerDown(&event)) == Propagation::Stop {
            break;
        }
    }
}

/// Ends every press and drag without a release.
pub(crate) fn cancel(tree: &Shared) {
    super::drag::cancel(tree);
    control::cancel_capture(tree);
    {
        let mut inner = tree.borrow_mut();
        if inner.drag.take().is_some() {
            inner.needs_paint = true;
        }
        inner.pressed = None;
        inner.release_pressed();
    }
    settle(tree);
}

pub(crate) fn released(tree: &Shared, position: Point, button: MouseButton) {
    if tree.borrow().swallowed == Some(button) {
        tree.borrow_mut().swallowed = None;
        return;
    }
    if button == MouseButton::Left && super::drag::pointer_released(tree, position) {
        let hover_chain = tree.borrow().hit_chain(position);
        update_hover(tree, hover_chain, position);
        return;
    }
    let hover_chain = tree.borrow().hit_chain(position);
    update_hover(tree, hover_chain, position);
    let (clicks, captor) = {
        let mut inner = tree.borrow_mut();
        let mut captor = None;
        if button == MouseButton::Left {
            // A press on a scrollbar never sets a click target, so ending its drag clicks
            // nothing.
            if let Some(drag) = inner.drag.take() {
                inner.needs_paint = true;
                if let Drag::Capture { id } = drag {
                    captor = Some(id);
                }
            }
            inner.release_pressed();
        }
        (inner.clicks.count, captor)
    };
    settle(tree);
    if let Some(id) = captor {
        let inside = tree.borrow().hit_chain(position).contains(&id);
        let event = pointer_event(tree, id, position, clicks);
        let release = ControlEvent::PointerUp {
            event: &event,
            inside,
        };
        control::send(tree, id, &release);
    }
    let chain = tree.borrow().input_chain(position);
    dispatch_nearest(
        tree,
        &chain,
        HandlerKind::Up,
        position,
        Some(button),
        clicks,
    );
    if button == MouseButton::Right {
        context_menu(tree, &chain, position);
    }
    if button != MouseButton::Left {
        return;
    }
    let pressed = tree.borrow_mut().pressed.take();
    if let Some(target) = pressed
        && chain.contains(&target)
    {
        let clickable = tree
            .borrow()
            .nodes
            .get(target)
            .and_then(|node| node.control.as_ref())
            .is_some_and(|control| control.is_clickable());
        if clickable {
            control::send(tree, target, &ControlEvent::Click);
        }
        call(
            tree,
            target,
            HandlerKind::Click,
            position,
            Some(button),
            clicks,
        );
    }
}

pub(crate) fn left(tree: &Shared, position: Point) {
    update_hover(tree, Vec::new(), position);
    // The press goes on: the button may still be released back over the element.
    tree.borrow_mut().track_pressed(&[]);
    settle(tree);
}

/// Clicks an element without a pointer, as an assistive technology does. Returns false
/// when it takes no clicks.
pub(crate) fn click(tree: &Shared, id: ElementId, position: Point) -> bool {
    let (clickable, handled) = {
        let mut inner = tree.borrow_mut();
        let Some(node) = inner.nodes.get_mut(id) else {
            return false;
        };
        let clickable = node
            .control
            .as_ref()
            .is_some_and(|control| control.is_clickable());
        (clickable, node.handlers.click.is_some())
    };
    if clickable {
        control::send(tree, id, &ControlEvent::Click);
    }
    call(
        tree,
        id,
        HandlerKind::Click,
        position,
        Some(MouseButton::Left),
        1,
    );
    clickable || handled
}

/// The wheel turned or the touchpad scrolled over `position`. Custom [`Element::on_wheel`]
/// handlers run first from innermost to outermost; returning [`Propagation::Stop`] consumes the
/// event. Otherwise the innermost scroll container that can still move in that direction takes
/// the whole delta. Returns whether anything handled the wheel event.
pub(crate) fn wheel(
    tree: &Shared,
    position: Point,
    raw_delta: ScrollDelta,
    modifiers: Modifiers,
) -> bool {
    let chain = {
        let mut inner = tree.borrow_mut();
        inner.pointer = position;
        inner.input_chain(position)
    };

    for &id in &chain {
        let extracted = {
            let mut inner = tree.borrow_mut();
            let rect = inner.layout.rect(id);
            let handler = inner
                .nodes
                .get_mut(id)
                .and_then(|node| node.handlers.wheel.take());
            handler.map(|handler| (handler, rect))
        };
        let Some((mut handler, rect)) = extracted else {
            continue;
        };
        let local = rect
            .map(|rect| Point::new(position.x - rect.origin.x, position.y - rect.origin.y))
            .unwrap_or(position);
        let event = WheelEvent {
            position,
            local,
            delta: raw_delta,
            modifiers,
        };
        let propagation = handler(&event);
        if let Some(node) = tree.borrow_mut().nodes.get_mut(id)
            && node.handlers.wheel.is_none()
        {
            node.handlers.wheel = Some(handler);
        }
        if propagation == Propagation::Stop {
            settle(tree);
            return true;
        }
    }

    let mut delta = raw_delta.pixels();
    // With Shift held, a vertical wheel scrolls sideways.
    if modifiers.shift && delta.x == 0.0 {
        delta = Point::new(delta.y, 0.0);
    }
    let mut inner = tree.borrow_mut();
    for id in chain {
        let Some(scroll) = inner.nodes.get(id).and_then(|node| node.scroll.as_ref()) else {
            continue;
        };
        let (handle, axes) = (scroll.handle, scroll.axes);
        let range = inner.layout.scroll_range(id);
        let offset = inner.layout.scroll_offset(id);
        let next = Point::new(
            if axes.horizontal() {
                (offset.x + delta.x).clamp(0.0, range.width)
            } else {
                offset.x
            },
            if axes.vertical() {
                (offset.y + delta.y).clamp(0.0, range.height)
            } else {
                offset.y
            },
        );
        if next != offset {
            inner.defer(set_later(handle.offset, next));
            drop(inner);
            settle(tree);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::{Propagation, ScrollDelta, ViewTree, WheelEvent, container};
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    use vitral_core::{Point, Size};
    use vitral_layout::Length;

    #[test]
    fn on_wheel_consumes_or_propagates_events() {
        let child_events = Rc::new(RefCell::new(Vec::<WheelEvent>::new()));
        let parent_events = Rc::new(RefCell::new(Vec::<WheelEvent>::new()));
        let consume = Rc::new(Cell::new(true));

        let child_log = Rc::clone(&child_events);
        let parent_log = Rc::clone(&parent_events);
        let child_consume = Rc::clone(&consume);
        let tree = ViewTree::new(move || {
            container(
                container(())
                    .width(Length::Px(100.0))
                    .height(Length::Px(100.0))
                    .on_wheel(move |event| {
                        child_log.borrow_mut().push(*event);
                        if child_consume.get() {
                            Propagation::Stop
                        } else {
                            Propagation::Continue
                        }
                    }),
            )
            .width(Length::Px(200.0))
            .height(Length::Px(200.0))
            .on_wheel(move |event| {
                parent_log.borrow_mut().push(*event);
                Propagation::Stop
            })
        });
        let _ = tree.frame(Size::new(200.0, 200.0));

        // When child stops propagation, parent does not receive the wheel event.
        assert!(tree.wheel(
            Point::new(20.0, 30.0),
            ScrollDelta::Lines { x: 0.0, y: 1.0 }
        ));
        assert_eq!(child_events.borrow().len(), 1);
        assert_eq!(parent_events.borrow().len(), 0);
        assert_eq!(child_events.borrow()[0].local, Point::new(20.0, 30.0));

        // When child continues propagation, parent receives the wheel event.
        consume.set(false);
        assert!(tree.wheel(
            Point::new(20.0, 30.0),
            ScrollDelta::Pixels { x: 4.0, y: -8.0 }
        ));
        assert_eq!(child_events.borrow().len(), 2);
        assert_eq!(parent_events.borrow().len(), 1);
    }
}

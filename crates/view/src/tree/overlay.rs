//! Opening, placing and closing overlays.
//!
//! An overlay's root has its owner as its parent, so keys, actions, disabled state and
//! context follow the owner, but it is not one of the owner's children: it is laid out as
//! a child of the internal root, which fills the window, and painted and hit tested above
//! everything else, in the order overlays opened.

use super::{
    ElementId,
    animation::{Closing, Slot, Value},
    build::{build, remove_subtree},
    control::cancel_capture,
    focus,
    focus::set_focus,
    node::{Drag, Inner, Shared, settle},
};
use crate::overlay::{
    Content, DismissReason, OutsidePress, Overlay, OverlayMotion, OverlayOptions, Side, Spot,
    place, place_in_window,
};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use vitral_core::{Color, Point, Rect, Size};
use vitral_layout::{Inset, Length, Position};
use vitral_reactive::{Scope, Signal, current_scope, effect, untrack};

/// What an open overlay's root keeps.
pub(crate) struct OverlayState {
    pub options: Rc<RefCell<OverlayOptions>>,
    pub open: Signal<bool>,
    /// What had focus when it opened, which gets it back.
    pub restore: Option<ElementId>,
    /// The size limits its content set for itself.
    max_width: Length,
    max_height: Length,
    min_width: Length,
}

/// An overlay mounted by an owner.
struct Mounted {
    id: ElementId,
    scope: Scope,
}

/// Opens and closes the overlay of `owner` as its signal says.
pub(crate) fn attach(tree: &Shared, owner: ElementId, overlay: Overlay) {
    let Overlay {
        open,
        content,
        options,
    } = overlay;
    let options = Rc::new(RefCell::new(options));
    let content: Rc<RefCell<Content>> = Rc::new(RefCell::new(content));
    let mut mounted: Option<Mounted> = None;
    let weak: Weak<_> = Rc::downgrade(tree);
    // What the content builds lives under the owner, and sees its context.
    let owner_scope = current_scope();
    effect(move || {
        let wanted = open.get();
        let Some(tree) = weak.upgrade() else { return };
        untrack(|| {
            // An overlay closed by removing its owner is gone already.
            if mounted
                .as_ref()
                .is_some_and(|mounted| !tree.borrow().nodes.contains_key(mounted.id))
            {
                mounted = None;
            }
            if wanted && mounted.is_none() {
                // One still leaving goes at once, so there is never a second copy.
                finish_closing(&tree, owner);
                let scope = match owner_scope {
                    Some(owner) => owner.run(Scope::new),
                    None => Scope::new(),
                };
                // Taken before the content is built, which may move focus into itself.
                let restore = tree.borrow().focused;
                let element = scope.run(|| (content.borrow_mut())());
                let id = scope.run(|| build(&tree, element, Some(owner)));
                show(&tree, id, open, options.clone(), restore);
                mounted = Some(Mounted { id, scope });
            } else if !wanted && let Some(overlay) = mounted.take() {
                hide(&tree, overlay.id, overlay.scope);
            }
            settle(&tree);
        });
    });
}

/// Puts a built overlay root on top.
/// `restore` had focus before the overlay's content was built, and gets it back.
fn show(
    tree: &Shared,
    id: ElementId,
    open: Signal<bool>,
    options: Rc<RefCell<OverlayOptions>>,
    restore: Option<ElementId>,
) {
    let (initial_focus, focus_first, topmost, modal) = {
        let options = options.borrow();
        (
            options.initial_focus,
            options.focus_first,
            options.topmost,
            options.scrim.is_some(),
        )
    };
    {
        let mut inner = tree.borrow_mut();
        let Some(node) = inner.nodes.get_mut(id) else {
            return;
        };
        let state = OverlayState {
            options,
            open,
            restore,
            max_width: node.layout.max_width,
            max_height: node.layout.max_height,
            min_width: node.layout.min_width,
        };
        node.layout.position = Position::Absolute;
        node.layout.inset = Inset {
            top: Some(0.0),
            left: Some(0.0),
            right: None,
            bottom: None,
        };
        node.overlay = Some(state);
        let (style, measured) = (node.effective_layout(), node.is_measured());
        inner.layout.set_node(id, &style, measured);
        // Under the ones that stay on top.
        let position = if topmost {
            inner.overlays.len()
        } else {
            inner
                .overlays
                .iter()
                .position(|other| inner.is_topmost(*other))
                .unwrap_or(inner.overlays.len())
        };
        inner.overlays.insert(position, id);
        inner.sync_root_children();
        inner.refresh_disabled(id);
        inner.needs_layout = true;
        inner.enter(id);
    }
    settle(tree);
    if modal {
        // Whatever was held or under the pointer is behind it now.
        cancel_capture(tree);
        let mut inner = tree.borrow_mut();
        let behind: Vec<ElementId> = inner
            .hovered
            .iter()
            .chain(&inner.pressed_chain)
            .copied()
            .filter(|element| !inner.ancestors(*element).contains(&id))
            .collect();
        inner.forget_input(&behind);
    }
    // Content that took focus itself as it was built, through a focus handle, keeps it.
    let focused_inside = {
        let inner = tree.borrow();
        inner
            .focused
            .is_some_and(|focused| focused == id || inner.ancestors(focused).contains(&id))
    };
    let target = initial_focus
        .and_then(|element| element.get_untracked())
        .or_else(|| {
            (focus_first && !focused_inside)
                .then(|| focus::first_stop(&tree.borrow(), id))
                .flatten()
        });
    if let Some(target) = target {
        let visible = tree.borrow().focus_visible;
        set_focus(tree, Some(target), visible);
        // Once laid out, the focused element is scrolled into view.
        tree.borrow_mut().reveal_focus = Some(target);
    }
}

/// Removes at once the overlays of `owner` that are still animating away.
fn finish_closing(tree: &Shared, owner: ElementId) {
    loop {
        let closing = {
            let inner = tree.borrow();
            inner
                .closing
                .iter()
                .find(|closing| {
                    inner
                        .nodes
                        .get(closing.id)
                        .is_some_and(|node| node.parent == Some(owner))
                })
                .map(|closing| closing.id)
        };
        match closing {
            Some(id) => remove_subtree(tree, id),
            None => break,
        }
    }
}

/// Closes an overlay, giving focus back if it had it, and removes it, at once or once it
/// has animated away.
fn hide(tree: &Shared, id: ElementId, scope: Scope) {
    let (restore, had_focus, visible) = {
        let inner = tree.borrow();
        let restore = inner
            .nodes
            .get(id)
            .and_then(|node| node.overlay.as_ref())
            .and_then(|overlay| overlay.restore);
        let had_focus = inner
            .focused
            .is_some_and(|focused| inner.ancestors(focused).contains(&id));
        (restore, had_focus, inner.focus_visible)
    };
    if had_focus {
        // While the element still exists, so it hears that it lost focus.
        set_focus(tree, None, false);
    }
    let leaving = tree.borrow().exit_of(id);
    match leaving {
        Some((motion, side)) => leave(tree, id, scope, motion, side),
        None => {
            remove_subtree(tree, id);
            scope.dispose();
        }
    }
    if had_focus {
        let target = {
            let inner = tree.borrow();
            restore.filter(|id| {
                inner.nodes.contains_key(*id)
                    && !inner.is_disabled(*id)
                    && inner.is_in_view_tree(*id)
            })
        };
        if let Some(target) = target {
            set_focus(tree, Some(target), visible);
        }
    }
}

/// Keeps the overlay drawn, and nothing else, while it animates away.
fn leave(tree: &Shared, id: ElementId, scope: Scope, motion: OverlayMotion, side: Side) {
    // What floats from inside it goes at once.
    loop {
        let nested = {
            let inner = tree.borrow();
            inner
                .overlays
                .iter()
                .copied()
                .find(|other| *other != id && inner.ancestors(*other).contains(&id))
        };
        match nested {
            Some(nested) => remove_subtree(tree, nested),
            None => break,
        }
    }
    let captured = {
        let inner = tree.borrow();
        matches!(
            inner.drag,
            Some(Drag::Capture { id: captor }) if inner.ancestors(captor).contains(&id)
        )
    };
    if captured {
        cancel_capture(tree);
    }
    let mut inner = tree.borrow_mut();
    let position = inner.overlays.iter().position(|other| *other == id);
    let Some(position) = position else {
        drop(inner);
        scope.dispose();
        return;
    };
    inner.overlays.remove(position);
    inner.closing.push(Closing {
        id,
        scope,
        position,
    });
    inner.forget_input_inside(id);
    inner.move_property(id, Slot::Opacity, Value::Number(0.0), Some(motion.exit));
    inner.move_property(
        id,
        Slot::Offset,
        Value::Point(motion.away(side)),
        Some(motion.exit),
    );
    inner.needs_paint = true;
}

/// Closes an overlay on its own, and tells the application why.
pub(crate) fn dismiss(tree: &Shared, id: ElementId, reason: DismissReason) {
    let Some((open, options)) = tree
        .borrow()
        .nodes
        .get(id)
        .and_then(|node| node.overlay.as_ref())
        .map(|overlay| (overlay.open, overlay.options.clone()))
    else {
        return;
    };
    if !open.is_alive() {
        return;
    }
    let handler = options.borrow_mut().on_dismiss.take();
    open.set(false);
    settle(tree);
    if let Some(mut handler) = handler {
        handler(reason);
        let mut options = options.borrow_mut();
        if options.on_dismiss.is_none() {
            options.on_dismiss = Some(handler);
        }
    }
    settle(tree);
}

/// Closes every overlay that leaves with the window's focus, from the top.
pub(crate) fn dismiss_all(tree: &Shared, reason: DismissReason) {
    let overlays = tree.borrow().overlays.clone();
    for id in overlays.into_iter().rev() {
        let closes = tree
            .borrow()
            .overlay_options(id, |options| options.close_with_window_focus);
        if closes == Some(true) {
            dismiss(tree, id, reason);
        }
    }
}

/// Closes the topmost overlay that Escape closes, going past those that stay on top.
/// Returns whether the key was used: also when a modal overlay keeps it.
pub(crate) fn dismiss_top(tree: &Shared, reason: DismissReason) -> bool {
    let overlays = tree.borrow().overlays.clone();
    for id in overlays.into_iter().rev() {
        let found = tree.borrow().overlay_options(id, |options| {
            (options.escape, options.topmost, options.scrim.is_some())
        });
        match found {
            Some((true, ..)) => {
                dismiss(tree, id, reason);
                return true;
            }
            Some((false, _, true)) => return true,
            Some((false, true, false)) => {}
            _ => return false,
        }
    }
    false
}

/// A press at `point`: closes the overlays it is outside of, from the top, until one it is
/// inside, or on whose anchor it is, or a modal one. Returns whether the press is used up
/// by that.
pub(crate) fn press_outside(tree: &Shared, point: Point) -> bool {
    let overlays = tree.borrow().overlays.clone();
    let mut consumed = false;
    for id in overlays.into_iter().rev() {
        let (outside_press, modal, topmost) = {
            let inner = tree.borrow();
            let Some((outside_press, modal, topmost, anchored)) =
                inner.overlay_options(id, |options| {
                    (
                        options.outside_press,
                        options.scrim.is_some(),
                        options.topmost,
                        matches!(options.spot, Spot::Anchored),
                    )
                })
            else {
                continue;
            };
            let mut chain = Vec::new();
            let inside = inner.hit(id, point, &mut chain)
                || anchored
                    && inner
                        .anchor_rect(id)
                        .is_some_and(|anchor| anchor.contains(point));
            if inside {
                break;
            }
            (outside_press, modal, topmost)
        };
        match outside_press {
            OutsidePress::Consume => consumed = true,
            OutsidePress::PassThrough => {}
            OutsidePress::Ignore => consumed |= modal,
        }
        if outside_press != OutsidePress::Ignore && !topmost {
            dismiss(tree, id, DismissReason::OutsidePress);
        }
        if modal {
            // Nothing under it can be reached, so it is used up either way.
            return true;
        }
    }
    consumed
}

impl Inner {
    /// Lays out the internal root's children: the view and then the open overlays.
    pub(crate) fn sync_root_children(&mut self) {
        let Some(root) = self.root else { return };
        let Some(node) = self.nodes.get(root) else {
            return;
        };
        let mut children = node.children.clone();
        children.extend(self.painted_overlays());
        self.layout.set_children(root, &children);
    }

    /// The overlays to draw, the topmost last: the open ones, with those animating away
    /// where they were.
    pub(crate) fn painted_overlays(&self) -> Vec<ElementId> {
        let mut all = self.overlays.clone();
        for closing in &self.closing {
            all.insert(closing.position.min(all.len()), closing.id);
        }
        all
    }

    /// Reads an overlay's settings.
    pub(crate) fn overlay_options<R>(
        &self,
        id: ElementId,
        read: impl FnOnce(&OverlayOptions) -> R,
    ) -> Option<R> {
        let overlay = self.nodes.get(id)?.overlay.as_ref()?;
        let options = overlay.options.borrow();
        Some(read(&options))
    }

    fn is_topmost(&self, id: ElementId) -> bool {
        self.overlay_options(id, |options| options.topmost) == Some(true)
    }

    /// The modal overlay on top of the others, if any.
    pub(crate) fn top_modal(&self) -> Option<ElementId> {
        self.overlays.iter().rev().copied().find(|id| {
            self.is_overlay_shown(*id)
                && self.overlay_options(*id, |options| options.scrim.is_some()) == Some(true)
        })
    }

    /// The overlays at or above the top modal one, which are all that can be used while it
    /// is open.
    pub(crate) fn overlays_above_modal(&self) -> Option<&[ElementId]> {
        let modal = self.top_modal()?;
        let index = self.overlays.iter().position(|id| *id == modal)?;
        Some(&self.overlays[index..])
    }

    /// Whether a modal overlay keeps the element out of reach.
    pub(crate) fn is_behind_modal(&self, id: ElementId) -> bool {
        let Some(above) = self.overlays_above_modal() else {
            return false;
        };
        // An overlay belongs to its owner, so it counts by its own root, not its owner's.
        let root = self.overlay_of(id);
        !root.is_some_and(|root| above.contains(&root))
    }

    /// The color a modal overlay draws over what is under it, as solid as the overlay.
    pub(crate) fn scrim_of(&self, id: ElementId) -> Option<Color> {
        let scrim = self.overlay_options(id, |options| options.scrim.clone())??;
        let opacity = self.nodes.get(id)?.opacity.clamp(0.0, 1.0);
        let color = untrack(|| scrim());
        Some(color.with_alpha(color.a * opacity))
    }

    /// How an overlay animates, and the side it opens on.
    fn motion_of(&self, id: ElementId) -> Option<(OverlayMotion, Side)> {
        let overlay = self.nodes.get(id)?.overlay.as_ref()?;
        let (motion, side) = {
            let options = overlay.options.borrow();
            (options.motion.clone()?, options.placement.side)
        };
        Some((untrack(|| motion()), side))
    }

    /// How an overlay leaves, if it does so over time.
    fn exit_of(&self, id: ElementId) -> Option<(OverlayMotion, Side)> {
        self.motion_of(id)
            .filter(|(motion, _)| !self.timeline.reduced.get() && !motion.exit.duration().is_zero())
    }

    /// Starts an overlay's entrance.
    fn enter(&mut self, id: ElementId) {
        let Some((motion, side)) = self.motion_of(id) else {
            return;
        };
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        let (opacity, offset) = (node.opacity, node.offset);
        node.opacity = 0.0;
        node.offset = motion.away(side);
        self.move_property(
            id,
            Slot::Opacity,
            Value::Number(opacity),
            Some(motion.enter),
        );
        self.move_property(id, Slot::Offset, Value::Point(offset), Some(motion.enter));
    }

    /// Stops showing anything inside `id` as hovered or pressed.
    fn forget_input_inside(&mut self, id: ElementId) {
        let inside: Vec<ElementId> = self
            .hovered
            .iter()
            .chain(&self.pressed_chain)
            .copied()
            .filter(|element| self.ancestors(*element).contains(&id))
            .collect();
        self.forget_input(&inside);
        let dragging_inside = match self.drag {
            Some(Drag::Capture { id: element })
            | Some(Drag::Select {
                editor: element, ..
            })
            | Some(Drag::Thumb {
                scroll: element, ..
            }) => self.ancestors(element).contains(&id),
            None => false,
        };
        if dragging_inside {
            self.drag = None;
        }
    }

    /// Stops showing `elements` as hovered or pressed.
    fn forget_input(&mut self, elements: &[ElementId]) {
        for &element in elements {
            self.update_interaction(element, |state, value| state.hovered = value, false);
            self.update_interaction(element, |state, value| state.pressed = value, false);
        }
        self.hovered.retain(|element| !elements.contains(element));
        self.pressed_chain
            .retain(|element| !elements.contains(element));
        if self
            .pressed
            .is_some_and(|pressed| elements.contains(&pressed))
        {
            self.pressed = None;
        }
    }

    /// Whether the element is under the internal root, through parents.
    fn is_in_view_tree(&self, id: ElementId) -> bool {
        self.ancestors(id).last().copied() == self.root
    }

    /// The overlay that holds `id`, innermost first.
    pub(crate) fn overlay_of(&self, id: ElementId) -> Option<ElementId> {
        self.ancestors(id).into_iter().find(|ancestor| {
            self.nodes
                .get(*ancestor)
                .is_some_and(|node| node.overlay.is_some())
        })
    }

    /// Whether an overlay is shown: neither it nor anything it belongs to is hidden.
    pub(crate) fn is_overlay_shown(&self, id: ElementId) -> bool {
        self.ancestors(id)
            .iter()
            .all(|ancestor| self.nodes.get(*ancestor).is_some_and(|node| !node.hidden))
    }

    fn anchor_id(&self, id: ElementId) -> Option<ElementId> {
        let node = self.nodes.get(id)?;
        let overlay = node.overlay.as_ref()?;
        let anchor = overlay.options.borrow().anchor;
        anchor
            .and_then(|anchor| anchor.get_untracked())
            .or(node.parent)
    }

    fn anchor_rect(&self, id: ElementId) -> Option<Rect> {
        self.layout.rect(self.anchor_id(id)?)
    }

    /// Whether any of `id` shows through the elements around it that clip.
    fn is_visible_through_clips(&self, id: ElementId) -> bool {
        let Some(mut visible) = self.layout.rect(id) else {
            return false;
        };
        for ancestor in self.ancestors(id).into_iter().skip(1) {
            let Some(node) = self.nodes.get(ancestor) else {
                continue;
            };
            if node.clip
                && let Some(clip) = self.layout.rect(ancestor)
            {
                match visible.intersect(clip) {
                    Some(rest) => visible = rest,
                    None => return false,
                }
            }
            // An overlay is not clipped by what is around its owner.
            if node.overlay.is_some() {
                break;
            }
        }
        true
    }

    /// Places every overlay next to its anchor and limits its size to the room there.
    /// Returns the overlays whose anchor can no longer be seen.
    pub(crate) fn position_overlays(&mut self, window: Size) -> Vec<ElementId> {
        let mut gone = Vec::new();
        for id in self.overlays.clone() {
            let Some(spot) = self.overlay_options(id, |options| options.spot.clone()) else {
                continue;
            };
            let anchored = matches!(spot, Spot::Anchored);
            let Some(anchor) = self.anchor_id(id) else {
                gone.push(id);
                continue;
            };
            // Only what is placed beside an anchor leaves with it out of sight.
            if !self.is_overlay_shown(id)
                || self.is_disabled(id)
                || anchored && !self.is_visible_through_clips(anchor)
            {
                gone.push(id);
                continue;
            }
            let Some(rect) = self.layout.rect(id) else {
                continue;
            };
            let anchor = match &spot {
                Spot::Anchored => self.layout.rect(anchor),
                Spot::Point(point) => {
                    let point = untrack(|| point());
                    Some(Rect::new(point.x, point.y, 0.0, 0.0))
                }
                Spot::Center | Spot::Corner(_) => Some(Rect::default()),
            };
            let Some(anchor) = anchor else {
                continue;
            };
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            let Some(overlay) = &node.overlay else {
                continue;
            };
            let (placement, match_width) = {
                let options = overlay.options.borrow();
                (options.placement, options.match_anchor_width)
            };
            let position = match spot {
                Spot::Anchored => place(anchor, rect.size, window, placement),
                Spot::Point(_) => place(anchor, rect.size, window, placement.offset(0.0)),
                Spot::Center => place_in_window(rect.size, window, None),
                Spot::Corner(corner) => place_in_window(rect.size, window, Some(corner)),
            };
            let limit = |own: Length, room: f32| match own {
                Length::Px(own) => Length::Px(own.min(room)),
                _ => Length::Px(room),
            };
            let max_width = limit(overlay.max_width, position.max.width);
            let max_height = limit(overlay.max_height, position.max.height);
            let min_width = if match_width {
                Length::Px(anchor.size.width.min(position.max.width))
            } else {
                overlay.min_width
            };
            let resized = node.layout.max_width != max_width
                || node.layout.max_height != max_height
                || node.layout.min_width != min_width;
            if resized && let Some(node) = self.nodes.get_mut(id) {
                node.layout.max_width = max_width;
                node.layout.max_height = max_height;
                node.layout.min_width = min_width;
                let (style, measured) = (node.effective_layout(), node.is_measured());
                self.layout.set_node(id, &style, measured);
                self.needs_layout = true;
            }
            if self.layout.set_translation(id, position.origin) {
                self.needs_paint = true;
            }
        }
        gone
    }
}

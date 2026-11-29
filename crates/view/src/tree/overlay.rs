//! Opening, placing and closing overlays.
//!
//! An overlay's root has its owner as its parent, so keys, actions, disabled state and
//! context follow the owner, but it is not one of the owner's children: it is laid out as
//! a child of the internal root, which fills the window, and painted and hit tested above
//! everything else, in the order overlays opened.

use super::{
    ElementId,
    build::{build, remove_subtree},
    focus::set_focus,
    node::{Inner, Shared, settle},
};
use crate::overlay::{Content, DismissReason, OutsidePress, Overlay, OverlayOptions, place};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
};
use vitral_core::{Point, Rect, Size};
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
                let scope = match owner_scope {
                    Some(owner) => owner.run(Scope::new),
                    None => Scope::new(),
                };
                let element = scope.run(|| (content.borrow_mut())());
                let id = scope.run(|| build(&tree, element, Some(owner)));
                show(&tree, id, open, options.clone());
                mounted = Some(Mounted { id, scope });
            } else if !wanted && let Some(overlay) = mounted.take() {
                hide(&tree, overlay.id);
                overlay.scope.dispose();
            }
            settle(&tree);
        });
    });
}

/// Puts a built overlay root on top.
fn show(tree: &Shared, id: ElementId, open: Signal<bool>, options: Rc<RefCell<OverlayOptions>>) {
    let initial_focus = options.borrow().initial_focus;
    {
        let mut inner = tree.borrow_mut();
        let restore = inner.focused;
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
        inner.overlays.push(id);
        inner.sync_root_children();
        inner.refresh_disabled(id);
        inner.needs_layout = true;
    }
    settle(tree);
    if let Some(target) = initial_focus.and_then(|element| element.get_untracked()) {
        let visible = tree.borrow().focus_visible;
        set_focus(tree, Some(target), visible);
        // Once laid out, the focused element is scrolled into view.
        tree.borrow_mut().reveal_focus = Some(target);
    }
}

/// Removes an overlay, giving focus back if it had it.
fn hide(tree: &Shared, id: ElementId) {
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
    remove_subtree(tree, id);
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

/// Closes every overlay, from the top.
pub(crate) fn dismiss_all(tree: &Shared, reason: DismissReason) {
    let overlays = tree.borrow().overlays.clone();
    for id in overlays.into_iter().rev() {
        dismiss(tree, id, reason);
    }
}

/// Closes the overlay on top. Returns whether there was one.
pub(crate) fn dismiss_top(tree: &Shared, reason: DismissReason) -> bool {
    let top = tree.borrow().overlays.last().copied();
    match top {
        Some(id) => {
            dismiss(tree, id, reason);
            true
        }
        None => false,
    }
}

/// A press at `point`: closes the overlays it is outside of, from the top, until one it is
/// inside, or on whose anchor it is. Returns whether the press is used up by that.
pub(crate) fn press_outside(tree: &Shared, point: Point) -> bool {
    let overlays = tree.borrow().overlays.clone();
    let mut consumed = false;
    for id in overlays.into_iter().rev() {
        let outside_press = {
            let inner = tree.borrow();
            let Some(overlay) = inner.nodes.get(id).and_then(|node| node.overlay.as_ref()) else {
                continue;
            };
            let mut chain = Vec::new();
            let inside = inner.hit(id, point, &mut chain)
                || inner
                    .anchor_rect(id)
                    .is_some_and(|anchor| anchor.contains(point));
            if inside {
                break;
            }
            overlay.options.borrow().outside_press
        };
        consumed |= outside_press == OutsidePress::Consume;
        dismiss(tree, id, DismissReason::OutsidePress);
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
        children.extend(&self.overlays);
        self.layout.set_children(root, &children);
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
            let Some(anchor) = self.anchor_id(id) else {
                gone.push(id);
                continue;
            };
            if !self.is_overlay_shown(id)
                || self.is_disabled(id)
                || !self.is_visible_through_clips(anchor)
            {
                gone.push(id);
                continue;
            }
            let (Some(anchor), Some(rect)) = (self.layout.rect(anchor), self.layout.rect(id))
            else {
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
            let position = place(anchor, rect.size, window, placement);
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

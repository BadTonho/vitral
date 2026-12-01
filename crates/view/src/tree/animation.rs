//! Element properties on their way to new values, and advancing everything that moves.

use super::{
    ElementId,
    build::{bind, remove_subtree},
    node::{Change, Inner, Node, Shared, settle},
};
use crate::prop::Prop;
use std::{cell::Cell, rc::Rc, time::Duration};
use vitral_animation::{Interpolate, Transition, Tween};
use vitral_core::{Border, Color, Corners, Outline, Point, Shadow};
use vitral_reactive::Scope;

/// A property that can move to a new value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Background,
    Border,
    Corners,
    Shadow,
    Outline,
    Color,
    Opacity,
    Offset,
}

/// A value of an animatable property.
#[derive(Clone, PartialEq)]
pub(crate) enum Value {
    Color(Color),
    Border(Border),
    Corners(Corners),
    Shadow(Option<Shadow>),
    Outline(Option<Outline>),
    Number(f32),
    Point(Point),
}

impl Interpolate for Value {
    fn interpolate(&self, to: &Self, progress: f32) -> Self {
        match (self, to) {
            (Value::Color(a), Value::Color(b)) => Value::Color(a.interpolate(b, progress)),
            (Value::Border(a), Value::Border(b)) => Value::Border(a.interpolate(b, progress)),
            (Value::Corners(a), Value::Corners(b)) => Value::Corners(a.interpolate(b, progress)),
            (Value::Shadow(a), Value::Shadow(b)) => Value::Shadow(a.interpolate(b, progress)),
            (Value::Outline(a), Value::Outline(b)) => Value::Outline(a.interpolate(b, progress)),
            (Value::Number(a), Value::Number(b)) => Value::Number(a.interpolate(b, progress)),
            (Value::Point(a), Value::Point(b)) => Value::Point(a.interpolate(b, progress)),
            _ => to.clone(),
        }
    }
}

impl Slot {
    /// The property's value now. `None` for a text color that is inherited, which has
    /// nothing to move from.
    fn read(self, node: &Node) -> Option<Value> {
        Some(match self {
            Slot::Background => Value::Color(node.paint.background),
            Slot::Border => Value::Border(node.paint.border),
            Slot::Corners => Value::Corners(node.paint.corners),
            Slot::Shadow => Value::Shadow(node.shadow),
            Slot::Outline => Value::Outline(node.outline),
            Slot::Color => Value::Color(node.color?),
            Slot::Opacity => Value::Number(node.opacity),
            Slot::Offset => Value::Point(node.offset),
        })
    }

    fn write(self, node: &mut Node, value: Value) {
        match (self, value) {
            (Slot::Background, Value::Color(color)) => node.paint.background = color,
            (Slot::Border, Value::Border(border)) => node.paint.border = border,
            (Slot::Corners, Value::Corners(corners)) => node.paint.corners = corners,
            (Slot::Shadow, Value::Shadow(shadow)) => node.shadow = shadow,
            (Slot::Outline, Value::Outline(outline)) => node.outline = outline,
            (Slot::Color, Value::Color(color)) => node.color = Some(color),
            (Slot::Opacity, Value::Number(opacity)) => node.opacity = opacity,
            (Slot::Offset, Value::Point(offset)) => node.offset = offset,
            _ => {}
        }
    }
}

pub(crate) struct Track {
    pub id: ElementId,
    pub slot: Slot,
    tween: Tween<Value>,
}

/// An overlay shown while it animates away. It takes no input and is not described to
/// assistive technologies.
pub(crate) struct Closing {
    pub id: ElementId,
    /// What its content created, stopped once it is gone.
    pub scope: Scope,
    /// Where it was among the open overlays, to draw it there.
    pub position: usize,
}

impl Inner {
    /// Moves a property of `id` to `value`, or sets it at once when `transition` is
    /// `None` or motion is reduced.
    pub fn move_property(
        &mut self,
        id: ElementId,
        slot: Slot,
        value: Value,
        transition: Option<Transition>,
    ) {
        let now = self.now();
        let reduced = self.timeline.reduced.get();
        let Some(node) = self.nodes.get_mut(id) else {
            return;
        };
        let running = self
            .tracks
            .iter()
            .position(|track| track.id == id && track.slot == slot);
        let current = slot.read(node);
        let heading = match running {
            Some(index) => Some(self.tracks[index].tween.target().clone()),
            None => current.clone(),
        };
        if heading.as_ref() == Some(&value) && transition.is_some() {
            return;
        }
        let transition =
            transition.filter(|transition| !reduced && !transition.duration().is_zero());
        match (transition, current) {
            (Some(transition), Some(current)) => match running {
                Some(index) => self.tracks[index].tween.retarget(value, now, transition),
                None => self.tracks.push(Track {
                    id,
                    slot,
                    tween: Tween::new(current, value, now, transition),
                }),
            },
            _ => {
                if let Some(index) = running {
                    self.tracks.swap_remove(index);
                }
                slot.write(node, value);
            }
        }
        self.needs_paint = true;
    }

    /// Sets every moving property to its value at `now`, dropping those that arrived, or
    /// all of them when motion is reduced.
    fn advance_tracks(&mut self, now: Duration) {
        if self.tracks.is_empty() {
            return;
        }
        let reduced = self.timeline.reduced.get();
        let nodes = &mut self.nodes;
        self.tracks.retain(|track| {
            let Some(node) = nodes.get_mut(track.id) else {
                return false;
            };
            if reduced || track.tween.is_finished(now) {
                track.slot.write(node, track.tween.target().clone());
                false
            } else {
                track.slot.write(node, track.tween.value(now));
                true
            }
        });
        self.needs_paint = true;
    }

    pub fn is_animating(&self) -> bool {
        !self.tracks.is_empty() || !self.closing.is_empty() || self.timeline.is_animating()
    }

    /// Whether the element is part of an overlay that is animating away.
    pub fn is_closing(&self, id: ElementId) -> bool {
        !self.closing.is_empty()
            && self
                .ancestors(id)
                .iter()
                .any(|ancestor| self.closing.iter().any(|closing| closing.id == *ancestor))
    }
}

/// Moves everything on to the clock's time: animated values, due timers, element
/// properties, and overlays that finished leaving. The tree must not be borrowed.
pub(crate) fn advance(tree: &Shared) {
    let timeline = tree.borrow().timeline.clone();
    timeline.advance();
    settle(tree);
    let gone: Vec<Closing> = {
        let mut inner = tree.borrow_mut();
        let now = inner.now();
        inner.advance_tracks(now);
        let Inner {
            closing, tracks, ..
        } = &mut *inner;
        let (moving, done) = std::mem::take(closing)
            .into_iter()
            .partition(|closing| tracks.iter().any(|track| track.id == closing.id));
        *closing = moving;
        done
    };
    for closing in gone {
        remove_subtree(tree, closing.id);
        closing.scope.dispose();
    }
    settle(tree);
}

/// Stores a property that moves to new values when the element has a transition. The first
/// value is set at once.
pub(crate) fn bind_animated<T: 'static>(
    tree: &Shared,
    id: ElementId,
    prop: Prop<T>,
    slot: Slot,
    wrap: fn(T) -> Value,
) {
    let first = Rc::new(Cell::new(true));
    let weak = Rc::downgrade(tree);
    match prop {
        Prop::Static(value) => {
            let mut inner = tree.borrow_mut();
            inner.move_property(id, slot, wrap(value), None);
        }
        Prop::Dynamic(compute) => {
            vitral_reactive::effect(move || {
                // Computed before borrowing the tree, so the closure may read anything.
                let value = compute();
                if let Some(tree) = weak.upgrade() {
                    {
                        let mut inner = tree.borrow_mut();
                        let transition = (!first.replace(false))
                            .then(|| inner.nodes.get(id).and_then(|node| node.transition))
                            .flatten();
                        inner.move_property(id, slot, wrap(value), transition);
                    }
                    settle(&tree);
                }
            });
        }
    }
}

/// Stores how the element's properties move.
pub(crate) fn bind_transition(tree: &Shared, id: ElementId, prop: Prop<Option<Transition>>) {
    bind(tree, id, prop, |node, value| {
        node.transition = value;
        Change::Paint
    });
}

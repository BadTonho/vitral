//! A resizable division between two panes.

use crate::{Binding, advanced::item, look::use_look};
use std::cell::Cell;
use vitral_core::{Point, Rect};
use vitral_view::{
    Control, ControlCx, ControlEvent, CursorIcon, Element, ElementRef, FocusHandle, NumericValue,
    Orientation, Propagation, Role, SemanticAction, Semantics, View, column, container, empty, row,
};

const DIVIDER: f32 = 8.0;
const STEP: f32 = 0.05;

/// Two panes separated by a draggable divider. Horizontal places panes side-by-side.
/// The bound ratio is the first pane's fraction of the space, excluding the divider.
pub fn split_pane(
    label: impl Into<String>,
    direction: Orientation,
    ratio: impl Into<Binding<f32>>,
    first: impl View,
    second: impl View,
) -> SplitPane {
    SplitPane {
        label: label.into(),
        direction,
        ratio: ratio.into(),
        first: first.into_element(),
        second: second.into_element(),
        minimums: [0.0; 2],
    }
}

#[must_use = "a component does nothing until it is part of a view"]
pub struct SplitPane {
    label: String,
    direction: Orientation,
    ratio: Binding<f32>,
    first: Element,
    second: Element,
    minimums: [f32; 2],
}

impl SplitPane {
    /// Minimum pane sizes in logical pixels. If the parent is smaller than both minimums
    /// combined, the contents at the far edge are clipped.
    pub fn minimums(mut self, first: f32, second: f32) -> Self {
        self.minimums = [first, second].map(|value| {
            if value.is_finite() {
                value.max(0.0)
            } else {
                0.0
            }
        });
        self
    }
}

fn fraction(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

struct Divider {
    ratio: Binding<f32>,
    direction: Orientation,
    parent: ElementRef,
    minimums: [f32; 2],
    grab: Cell<Option<f32>>,
}

impl Divider {
    fn horizontal(&self) -> bool {
        self.direction == Orientation::Horizontal
    }

    fn coordinate(&self, point: Point) -> f32 {
        if self.horizontal() { point.x } else { point.y }
    }

    fn space(&self, rect: Rect) -> f32 {
        let total = if self.horizontal() {
            rect.size.width
        } else {
            rect.size.height
        };
        (total - DIVIDER).max(0.0)
    }

    fn set(&self, cx: &ControlCx<'_>, ratio: f32) {
        if let Some(rect) = cx.rect_of(self.parent) {
            let space = self.space(rect);
            if space > 0.0 && space >= self.minimums.iter().sum() {
                let minimum = self.minimums[0] / space;
                let maximum = 1.0 - self.minimums[1] / space;
                self.ratio
                    .set(fraction(ratio).clamp(minimum.min(maximum), maximum));
            }
        }
    }

    fn current(&self, cx: &ControlCx<'_>) -> f32 {
        match (cx.rect_of(self.parent), cx.rect()) {
            (Some(parent), Some(divider)) if self.space(parent) > 0.0 => {
                self.coordinate(divider.origin - parent.origin) / self.space(parent)
            }
            _ => fraction(self.ratio.get()),
        }
    }
}

impl Control for Divider {
    fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
        match event {
            ControlEvent::PointerDown(event) => {
                self.grab.set(Some(self.coordinate(event.local)));
                cx.capture_pointer();
                cx.focus(false);
            }
            ControlEvent::PointerDrag(event) => {
                if let (Some(grab), Some(parent)) = (self.grab.get(), cx.rect_of(self.parent)) {
                    let ratio = (self.coordinate(event.position - parent.origin) - grab)
                        / self.space(parent);
                    self.set(cx, ratio);
                }
            }
            ControlEvent::PointerUp { .. } | ControlEvent::PointerCancel => self.grab.set(None),
            ControlEvent::Assistive(SemanticAction::Increment) => {
                self.set(cx, self.current(cx) + STEP)
            }
            ControlEvent::Assistive(SemanticAction::Decrement) => {
                self.set(cx, self.current(cx) - STEP)
            }
            ControlEvent::Assistive(SemanticAction::SetNumericValue(value)) => {
                self.set(cx, (*value / 100.0) as f32)
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

impl View for SplitPane {
    fn into_element(self) -> Element {
        use vitral_view::ControlAction;
        let parent = ElementRef::new();
        let focus = FocusHandle::new();
        let horizontal = self.direction == Orientation::Horizontal;
        let divider = Divider {
            ratio: self.ratio.clone(),
            direction: self.direction,
            parent,
            minimums: self.minimums,
            grab: Cell::new(None),
        };

        struct KeyboardDivider(Divider);
        impl Control for KeyboardDivider {
            fn event(&self, cx: &mut ControlCx<'_>, event: &ControlEvent<'_>) -> Propagation {
                let divider = &self.0;
                if let ControlEvent::Command { action, .. } = event {
                    if !cx.is_target() {
                        return Propagation::Continue;
                    }
                    let ratio = match action {
                        ControlAction::Home => 0.0,
                        ControlAction::End => 1.0,
                        ControlAction::Left if divider.horizontal() => divider.current(cx) - STEP,
                        ControlAction::Right if divider.horizontal() => divider.current(cx) + STEP,
                        ControlAction::Up if !divider.horizontal() => divider.current(cx) - STEP,
                        ControlAction::Down if !divider.horizontal() => divider.current(cx) + STEP,
                        _ => return Propagation::Continue,
                    };
                    divider.set(cx, ratio);
                    Propagation::Stop
                } else {
                    divider.event(cx, event)
                }
            }
        }

        let ratio = self.ratio.clone();
        let first = container(self.first)
            .basis(0.0)
            .grow(move || fraction(ratio.get()))
            .clip();
        let ratio = self.ratio.clone();
        let second = container(self.second)
            .basis(0.0)
            .grow(move || 1.0 - fraction(ratio.get()))
            .clip();
        let value = self.ratio;
        let grip = item(&use_look().splitter, empty(), focus, || false)
            .shrink(0.0)
            .focus(focus)
            .control(KeyboardDivider(divider))
            .semantics(
                Semantics::new(Role::Splitter)
                    .label(self.label)
                    .orientation(if horizontal {
                        Orientation::Vertical
                    } else {
                        Orientation::Horizontal
                    })
                    .numeric(move || NumericValue {
                        value: Some(f64::from(fraction(value.get())) * 100.0),
                        min: Some(0.0),
                        max: Some(100.0),
                        step: Some(f64::from(STEP) * 100.0),
                    }),
            );
        let result = if horizontal {
            row((
                first.min_width(self.minimums[0]),
                grip.width(DIVIDER).cursor(CursorIcon::ResizeHorizontal),
                second.min_width(self.minimums[1]),
            ))
        } else {
            column((
                first.min_height(self.minimums[0]),
                grip.height(DIVIDER).cursor(CursorIcon::ResizeVertical),
                second.min_height(self.minimums[1]),
            ))
        };
        result.element_ref(parent).clip()
    }
}
